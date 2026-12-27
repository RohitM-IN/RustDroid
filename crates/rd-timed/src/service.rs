//! Answers applications, keeps the alarms on the data partition and opens what is due.

use crate::alarms::Alarms;
use rd_interfaces::time::{Alarm, Cancel, CancelAll, List, NAME, Set, TakeFired};
use rd_interfaces::{apps, ids, packages};
use rd_ipc_core::{CallError, Method, dispatch};
use rd_service::{Error, connect};
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const DIRECTORY: &str = "/data/rd-timed";
/// How often it looks for what is due.
const TICK: Duration = Duration::from_millis(250);

struct Store {
    alarms: Alarms,
    /// Where they are kept, if there is a data partition.
    file: Option<PathBuf>,
}

impl Store {
    /// Writes through a temporary file, so that power loss leaves the old or the new contents.
    fn save(&self) -> io::Result<()> {
        let Some(path) = &self.file else {
            return Ok(());
        };
        let temporary = path.with_extension("tmp");
        let mut file = File::create(&temporary)?;
        file.write_all(self.alarms.serialize().as_bytes())?;
        file.sync_all()?;
        fs::rename(&temporary, path)?;
        File::open(DIRECTORY)?.sync_all()
    }

    fn keep(&self) -> Result<(), CallError> {
        let failed = |e: io::Error| CallError::Failed(format!("not saved: {e}"));
        self.save().map_err(failed)
    }
}

fn locked(store: &Mutex<Store>) -> MutexGuard<'_, Store> {
    store.lock().unwrap_or_else(PoisonError::into_inner)
}

fn now() -> u64 {
    let passed = SystemTime::now().duration_since(UNIX_EPOCH);
    passed.map_or(0, |passed| passed.as_millis() as u64)
}

fn installed() -> Result<Vec<packages::Installed>, Error> {
    Ok(connect(packages::NAME)?.invoke::<packages::List>(&())?)
}

fn open(app: &str) -> Result<(), Error> {
    Ok(connect(apps::NAME)?.invoke::<apps::Open>(&app.to_owned())?)
}

/// Opens each application with something due. What fails is tried again on the next tick.
fn ring(store: &Mutex<Store>) {
    let due = locked(store).alarms.due(now());
    if due.is_empty() {
        return;
    }
    let Ok(installed) = installed() else {
        return;
    };
    for (app, uid) in due {
        // Unlocked while opening: the application may ask what fired before this returns.
        let there = installed.iter().any(|a| a.id == app && a.uid == uid);
        if there && open(&app).is_err() {
            continue;
        }
        let mut store = locked(store);
        if there {
            println!("[TIME] alarm: opened {app}");
            store.alarms.woke(uid, now());
        } else {
            store.alarms.forget(uid);
        }
        if let Err(error) = store.save() {
            println!("[TIME] cannot save: {error}");
        }
    }
}

/// The application that runs as `uid`. Only installed applications have alarms.
fn application(uid: u32) -> Result<String, CallError> {
    let installed = installed().map_err(|e| CallError::Failed(e.to_string()))?;
    let found = installed.into_iter().find(|a| a.uid == uid);
    found.map(|a| a.id).ok_or(CallError::PermissionDenied)
}

pub fn run() -> io::Result<()> {
    let file = Path::new(DIRECTORY)
        .is_dir()
        .then(|| Path::new(DIRECTORY).join("alarms"));
    let alarms = match &file {
        Some(path) => match fs::read_to_string(path) {
            Ok(text) => Alarms::parse(&text),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Alarms::default(),
            Err(e) => return Err(e),
        },
        None => {
            println!("[TIME] no data partition; alarms will not survive a restart");
            Alarms::default()
        }
    };
    let store = Arc::new(Mutex::new(Store { alarms, file }));

    let ringing = Arc::clone(&store);
    thread::spawn(move || {
        loop {
            ring(&ringing);
            thread::sleep(TICK);
        }
    });

    // Calls are about the caller's own alarms, told apart by the user the kernel reports.
    rd_service::publish_to_apps(NAME, move |peer, request, _| {
        let uid = peer.uid;
        if request.method == CancelAll::ID {
            if uid != ids::APPS {
                return Err(CallError::PermissionDenied);
            }
            return dispatch::<CancelAll>(request, |app| {
                let mut store = locked(&store);
                if store.alarms.cancel_all(&app) {
                    println!("[TIME] alarms cancelled: {app}");
                    store.keep()?;
                }
                Ok(())
            });
        }
        if uid < ids::FIRST_APP {
            return Err(CallError::PermissionDenied);
        }
        match request.method {
            Set::ID => dispatch::<Set>(request, |(id, at)| {
                let app = application(uid)?;
                let mut store = locked(&store);
                if !store.alarms.set(&app, uid, id, at) {
                    return Err(CallError::Failed("too many alarms".into()));
                }
                store.keep()
            }),
            Cancel::ID => dispatch::<Cancel>(request, |id| {
                let mut store = locked(&store);
                if store.alarms.cancel(uid, id) {
                    store.keep()?;
                }
                Ok(())
            }),
            List::ID => dispatch::<List>(request, |()| {
                let mine = locked(&store).alarms.of(uid).into_iter();
                Ok(mine.map(|(id, at)| Alarm { id, at }).collect())
            }),
            _ => dispatch::<TakeFired>(request, |()| {
                let mut store = locked(&store);
                let fired = store.alarms.take_fired(uid, now());
                if !fired.is_empty() {
                    store.keep()?;
                }
                Ok(fired)
            }),
        }
    })
}
