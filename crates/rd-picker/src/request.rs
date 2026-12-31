//! Who may ask for a file, the request being answered, and how each one went.

use crate::folders::{self, Spot};
use rd_interfaces::picker::{Choice, ENDINGS, LONGEST_NAME, NAME, Open, Outcome, Save};
use rd_interfaces::{apps, packages};
use rd_ipc_core::{CallError, Method, dispatch};
use rd_service::{Error, connect};
use std::collections::BTreeMap;
use std::fs::File;
use std::io;
use std::os::fd::OwnedFd;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

/// What the user is being asked for.
#[derive(Clone)]
pub enum Wanted {
    /// A file with one of these endings, or any if there are none.
    Open(Vec<String>),
    /// A place to keep a file of this name.
    Save(String),
}

/// What is on screen.
#[derive(Clone)]
pub struct Asked {
    pub number: u64,
    /// The application that asked.
    pub id: String,
    pub name: String,
    pub wanted: Wanted,
}

#[derive(Default)]
struct State {
    last: u64,
    /// The request the user has not answered, with the application's file.
    pending: Option<(Asked, u32, Arc<File>)>,
    /// How each user's latest request went, by its number.
    outcomes: BTreeMap<u32, (u64, Choice)>,
}

#[derive(Default)]
pub struct Requests {
    state: Mutex<State>,
    asked: Condvar,
}

impl Requests {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits for something to ask the user.
    pub fn next(&self) -> Asked {
        let mut state = self.lock();
        loop {
            if let Some((asked, ..)) = &state.pending {
                return asked.clone();
            }
            state = self
                .asked
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// Whether this request is still the one to answer.
    pub fn open(&self, number: u64) -> bool {
        let state = self.lock();
        state.pending.as_ref().is_some_and(|p| p.0.number == number)
    }

    /// Takes the request off the screen, leaving how it went to be told.
    fn take(&self, number: u64, choice: Choice) -> Option<(u32, Arc<File>)> {
        let mut state = self.lock();
        let (asked, uid, file) = state.pending.take_if(|p| p.0.number == number)?;
        state.outcomes.insert(uid, (asked.number, choice));
        Some((uid, file))
    }

    fn finish(&self, uid: u32, number: u64, choice: Choice) {
        let mut state = self.lock();
        // A later request from the same application is left alone.
        if state.outcomes.get(&uid).is_some_and(|o| o.0 == number) {
            state.outcomes.insert(uid, (number, choice));
        }
    }

    pub fn cancel(&self, number: u64) {
        if self.take(number, Choice::Cancelled).is_some() {
            println!("[PICKER] cancelled");
        }
    }

    /// The user chose `name` in `spot`: it is copied, while the screen goes away.
    pub fn open_file(self: &Arc<Self>, number: u64, spot: Spot, name: String) {
        self.copy(number, move |to| {
            folders::read(&spot, &name, to)?;
            println!("[PICKER] opened {name}");
            Ok(name)
        });
    }

    /// The user chose `spot` to keep the file in.
    pub fn save_file(self: &Arc<Self>, number: u64, spot: Spot, name: String) {
        self.copy(number, move |from| {
            let kept = folders::keep(&spot, &name, from)?;
            println!("[PICKER] saved {kept}");
            Ok(kept)
        });
    }

    fn copy(
        self: &Arc<Self>,
        number: u64,
        with: impl FnOnce(&File) -> io::Result<String> + Send + 'static,
    ) {
        let Some((uid, file)) = self.take(number, Choice::Waiting) else {
            return;
        };
        let requests = Arc::clone(self);
        std::thread::spawn(move || {
            let choice = match with(&file) {
                Ok(name) => Choice::Done(name),
                Err(error) => {
                    println!("[PICKER] cannot copy: {error}");
                    Choice::Failed
                }
            };
            // Closed before the application is told, so that what was written is all there.
            drop(file);
            requests.finish(uid, number, choice);
        });
    }

    fn ask(&self, uid: u32, wanted: Wanted, mut files: Vec<OwnedFd>) -> Result<u64, CallError> {
        let file = File::from(files.pop().ok_or(CallError::InvalidArguments)?);
        // A pipe or a device could be read or written for ever.
        if !file.metadata().is_ok_and(|m| m.is_file()) {
            return Err(CallError::InvalidArguments);
        }
        let app = on_screen(uid)
            .map_err(|e| CallError::Failed(e.to_string()))?
            .ok_or(CallError::PermissionDenied)?;
        let mut state = self.lock();
        state.last += 1;
        let number = state.last;
        let asked = Asked {
            number,
            id: app.id,
            name: app.name,
            wanted,
        };
        println!("[PICKER] asked by {}", asked.id);
        // Whatever another had asked is given up: it has left the screen.
        if let Some((old, other, _)) = state.pending.replace((asked, uid, Arc::new(file))) {
            state
                .outcomes
                .insert(other, (old.number, Choice::Cancelled));
        }
        self.asked.notify_all();
        Ok(number)
    }

    fn outcome(&self, uid: u32, number: u64) -> Choice {
        let mut state = self.lock();
        let pending = state.pending.as_ref();
        if pending.is_some_and(|p| p.1 == uid && p.0.number == number) {
            return Choice::Waiting;
        }
        match state.outcomes.get(&uid) {
            Some((of, Choice::Waiting)) if *of == number => Choice::Waiting,
            Some((of, _)) if *of == number => state
                .outcomes
                .remove(&uid)
                .map_or(Choice::Failed, |(_, choice)| choice),
            // Unknown, as after this service was restarted.
            _ => Choice::Failed,
        }
    }
}

/// The application the user `uid` runs, if it is the one on screen.
fn on_screen(uid: u32) -> Result<Option<packages::Installed>, Error> {
    let installed = connect(packages::NAME)?.invoke::<packages::List>(&())?;
    let Some(app) = installed.into_iter().find(|a| a.uid == uid) else {
        return Ok(None);
    };
    Ok(shown(&app.id)?.then_some(app))
}

/// Whether the application is the one on screen.
pub fn shown(id: &str) -> Result<bool, Error> {
    let current = connect(apps::NAME)?.invoke::<apps::Current>(&())?;
    Ok(current.as_deref() == Some(id))
}

pub fn serve(requests: Arc<Requests>) -> io::Result<()> {
    rd_service::publish_to_apps(NAME, move |peer, call, files| match call.method {
        Open::ID => dispatch::<Open>(call, |endings| {
            if endings.len() > ENDINGS || endings.iter().any(|e| e.len() > 16) {
                return Err(CallError::InvalidArguments);
            }
            requests.ask(peer.uid, Wanted::Open(endings), files)
        }),
        Save::ID => dispatch::<Save>(call, |name| {
            if !folders::plain(&name) || name.len() > LONGEST_NAME {
                return Err(CallError::InvalidArguments);
            }
            requests.ask(peer.uid, Wanted::Save(name), files)
        }),
        _ => dispatch::<Outcome>(call, |number| Ok(requests.outcome(peer.uid, number))),
    })
}
