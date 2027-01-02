//! Answers applications and the system, and keeps which applications are turned off.

use crate::notices::Notices;
use rd_interfaces::notifications::{
    Act, Block, Blocked, Cancel, Dismiss, List, NAME, Notification, Post, PostFor, PostWith,
    TakeActions, Watch,
};
use rd_interfaces::{ids, packages};
use rd_ipc_core::{CallError, Method, dispatch};
use rd_service::{Changes, connect};
use std::fs;
use std::io;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const BLOCKED: &str = "/data/rd-notifyd/blocked";
/// How often it looks for applications that have been uninstalled.
const TIDY: Duration = Duration::from_secs(3);

fn locked(notices: &Mutex<Notices>) -> MutexGuard<'_, Notices> {
    notices.lock().unwrap_or_else(PoisonError::into_inner)
}

fn installed() -> Result<Vec<packages::Installed>, CallError> {
    let failed = |e: rd_service::Error| CallError::Failed(e.to_string());
    let mut service = connect(packages::NAME).map_err(failed)?;
    let found = service.invoke::<packages::List>(&());
    found.map_err(|e| failed(e.into()))
}

/// Writes through a temporary file, so that power loss leaves the old or the new contents.
fn save(notices: &Notices) -> Result<(), CallError> {
    let path = Path::new(BLOCKED);
    // Without a data partition the choice lasts until restart.
    if !path.parent().is_some_and(Path::is_dir) {
        return Ok(());
    }
    let temporary = path.with_extension("tmp");
    let written = fs::write(&temporary, notices.serialize());
    let kept = written.and_then(|()| fs::rename(&temporary, path));
    kept.map_err(|e| CallError::Failed(format!("not saved: {e}")))
}

/// Drops those of applications that are no longer installed.
fn tidy(notices: &Mutex<Notices>, changes: &Changes) {
    loop {
        thread::sleep(TIDY);
        if locked(notices).list().is_empty() {
            continue;
        }
        let Ok(there) = installed() else { continue };
        let kept = |n: &Notification| {
            let by = |uid| uid == n.uid || n.uid == ids::DOWNLOADS;
            there.iter().any(|a| a.id == n.app && by(a.uid))
        };
        if locked(notices).retain(kept) {
            changes.changed();
        }
    }
}

/// Shows an application's own: its ID for it, the title, the text and the buttons.
fn post(
    notices: &Mutex<Notices>,
    changes: &Changes,
    uid: u32,
    (id, title, text, actions): (u32, String, String, Vec<String>),
) -> Result<(), CallError> {
    let found = installed()?.into_iter().find(|a| a.uid == uid);
    let app = found.ok_or(CallError::PermissionDenied)?;
    let new = Notification {
        app: app.id,
        name: app.name,
        uid,
        id,
        title,
        text,
        ongoing: false,
        progress: None,
        actions,
    };
    let name = new.app.clone();
    if !locked(notices).post(new) {
        return Err(CallError::Failed("not shown".into()));
    }
    println!("[NOTIFY] posted by {name}");
    changes.changed();
    Ok(())
}

pub fn run() -> io::Result<()> {
    let notices = match fs::read_to_string(BLOCKED) {
        Ok(text) => Notices::parse(&text),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Notices::default(),
        Err(e) => return Err(e),
    };
    let notices = Arc::new(Mutex::new(notices));
    // A version that a restarted service will not repeat.
    let started = SystemTime::now().duration_since(UNIX_EPOCH);
    let changes = Changes::new(started.map_or(0, |age| age.as_nanos() as u64));

    let (tidied, told) = (Arc::clone(&notices), changes.clone());
    thread::spawn(move || tidy(&tidied, &told));

    let announced = changes.clone();
    rd_service::publish_watched::<Watch, _>(NAME, announced, move |peer, request, _| {
        let uid = peer.uid;
        // An application's own, told apart by the user the kernel reports.
        if request.method == Post::ID {
            return dispatch::<Post>(request, |(id, title, text)| {
                post(&notices, &changes, uid, (id, title, text, Vec::new()))
            });
        }
        if request.method == PostWith::ID {
            return dispatch::<PostWith>(request, |new| post(&notices, &changes, uid, new));
        }
        if request.method == TakeActions::ID {
            return dispatch::<TakeActions>(request, |()| Ok(locked(&notices).take_pressed(uid)));
        }
        if request.method == PostFor::ID {
            return dispatch::<PostFor>(request, |new| {
                if uid != ids::DOWNLOADS {
                    return Err(CallError::PermissionDenied);
                }
                // Under its own user, so that no number meets one of the application's.
                if locked(&notices).post(Notification { uid, ..new }) {
                    changes.changed();
                }
                Ok(())
            });
        }
        if request.method == Cancel::ID {
            return dispatch::<Cancel>(request, |id| {
                if uid < ids::FIRST_APP {
                    return Err(CallError::PermissionDenied);
                }
                if locked(&notices).remove(uid, id) {
                    changes.changed();
                }
                Ok(())
            });
        }
        if !rd_service::is_system(uid) {
            return Err(CallError::PermissionDenied);
        }
        match request.method {
            Watch::ID => dispatch::<Watch>(request, |()| Ok(changes.version())),
            List::ID => dispatch::<List>(request, |()| Ok(locked(&notices).list().to_vec())),
            Dismiss::ID => dispatch::<Dismiss>(request, |(of, id)| {
                if locked(&notices).remove(of, id) {
                    changes.changed();
                }
                Ok(())
            }),
            Act::ID => dispatch::<Act>(request, |(of, id, action)| {
                if locked(&notices).act(of, id, action) {
                    changes.changed();
                }
                Ok(())
            }),
            Block::ID => dispatch::<Block>(request, |(app, blocked)| {
                let mut notices = locked(&notices);
                notices.block(&app, blocked);
                changes.changed();
                save(&notices)
            }),
            _ => dispatch::<Blocked>(request, |app| Ok(locked(&notices).blocked(&app))),
        }
    })
}
