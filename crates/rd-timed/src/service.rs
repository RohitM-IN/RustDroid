//! Answers applications, keeps the alarms and work on the data partition and opens or starts
//! what is due.

use crate::alarms::Alarms;
use crate::jobs::{ALL, Conditions, Jobs};
use rd_interfaces::time::{
    Alarm, Cancel, CancelAll, CancelWork, FinishWork, List, NAME, Next, Schedule, Set, TakeFired,
    TakeWork, WatchWork,
};
use rd_interfaces::{apps, ids, network, packages, power};
use rd_ipc_core::{CallError, Method, dispatch};
use rd_service::{Changes, Error, connect};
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
    jobs: Jobs,
    /// Where they are kept, if there is a data partition.
    directory: Option<PathBuf>,
}

/// Writes through a temporary file, so that power loss leaves the old or the new contents.
fn write(directory: &Path, name: &str, contents: &str) -> io::Result<()> {
    let path = directory.join(name);
    let temporary = path.with_extension("tmp");
    let mut file = File::create(&temporary)?;
    file.write_all(contents.as_bytes())?;
    file.sync_all()?;
    fs::rename(&temporary, path)?;
    File::open(directory)?.sync_all()
}

impl Store {
    fn save(&self) -> io::Result<()> {
        let Some(directory) = &self.directory else {
            return Ok(());
        };
        write(directory, "alarms", &self.alarms.serialize())?;
        write(directory, "jobs", &self.jobs.serialize())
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

/// What the device has for work that needs it. What cannot be asked counts as missing, and a
/// device without a battery as on external power.
fn conditions() -> Conditions {
    let online = connect(network::NAME)
        .and_then(|mut n| Ok(n.invoke::<network::Interfaces>(&())?))
        .is_ok_and(|all| {
            let reaches = |i: &network::Interface| i.up && i.name != "lo" && i.address.is_some();
            all.iter().any(reaches)
        });
    let charging = connect(power::NAME)
        .and_then(|mut p| Ok(p.invoke::<power::Status>(&())?))
        .is_ok_and(|battery| battery.is_none_or(|b| b.plugged));
    Conditions {
        network: online,
        charging,
    }
}

/// What the device has, asked only if some work waits to know.
fn known(store: &Mutex<Store>) -> Conditions {
    if locked(store).jobs.waits_on_the_device(now()) {
        conditions()
    } else {
        ALL
    }
}

/// Starts each application with work due, without showing it, and tells those running.
fn start_work(store: &Mutex<Store>, changes: &Changes) {
    if locked(store).jobs.expire(now()) {
        changes.changed();
    }
    let has = known(store);
    let due = locked(store).jobs.due(now(), has);
    if due.is_empty() {
        return;
    }
    let Ok(installed) = installed() else {
        return;
    };
    for (app, uid) in due {
        let there = installed.iter().any(|a| a.id == app && a.uid == uid);
        let run = || {
            connect(apps::NAME)?
                .invoke::<apps::Run>(&app)
                .map_err(Error::from)
        };
        if there && run().is_err() {
            continue;
        }
        let mut store = locked(store);
        if there {
            println!("[TIME] work: started {app}");
            store.jobs.woke(uid, now(), has);
        } else {
            store.jobs.forget(uid);
        }
        if let Err(error) = store.save() {
            println!("[TIME] cannot save: {error}");
        }
        changes.changed();
    }
}

/// The application that runs as `uid`. Only installed applications have alarms and work.
fn application(uid: u32) -> Result<String, CallError> {
    let installed = installed().map_err(|e| CallError::Failed(e.to_string()))?;
    let found = installed.into_iter().find(|a| a.uid == uid);
    found.map(|a| a.id).ok_or(CallError::PermissionDenied)
}

pub fn run() -> io::Result<()> {
    let directory = Path::new(DIRECTORY);
    let directory = directory.is_dir().then(|| directory.to_owned());
    if directory.is_none() {
        println!("[TIME] no data partition; alarms and work will not survive a restart");
    }
    let read = |name: &str| match &directory {
        Some(directory) => match fs::read_to_string(directory.join(name)) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(String::new()),
            text => text,
        },
        None => Ok(String::new()),
    };
    let alarms = Alarms::parse(&read("alarms")?);
    let jobs = Jobs::parse(&read("jobs")?);
    let store = Arc::new(Mutex::new(Store {
        alarms,
        jobs,
        directory,
    }));
    // A version that a restarted service will not repeat.
    let changes = Changes::new(now());

    thread::spawn(crate::clock::keep);
    let (ringing, told) = (Arc::clone(&store), changes.clone());
    thread::spawn(move || {
        loop {
            ring(&ringing);
            start_work(&ringing, &told);
            thread::sleep(TICK);
        }
    });

    // Calls are about the caller's own, told apart by the user the kernel reports.
    let announced = changes.clone();
    rd_service::publish_watched::<WatchWork, _>(NAME, announced, move |peer, request, _| {
        let uid = peer.uid;
        if request.method == CancelAll::ID {
            if uid != ids::APPS {
                return Err(CallError::PermissionDenied);
            }
            return dispatch::<CancelAll>(request, |app| {
                let mut store = locked(&store);
                let alarms = store.alarms.cancel_all(&app);
                let work = store.jobs.cancel_all(&app);
                if alarms {
                    println!("[TIME] alarms cancelled: {app}");
                }
                if work {
                    println!("[TIME] work cancelled: {app}");
                }
                if alarms || work {
                    store.keep()?;
                }
                Ok(())
            });
        }
        // Says nothing of whose it is.
        if request.method == Next::ID {
            if uid != ids::BAR {
                return Err(CallError::PermissionDenied);
            }
            return dispatch::<Next>(request, |()| Ok(locked(&store).alarms.next()));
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
            TakeFired::ID => dispatch::<TakeFired>(request, |()| {
                let mut store = locked(&store);
                let fired = store.alarms.take_fired(uid, now());
                if !fired.is_empty() {
                    store.keep()?;
                }
                Ok(fired)
            }),
            Schedule::ID => dispatch::<Schedule>(request, |work| {
                let app = application(uid)?;
                let mut store = locked(&store);
                if !store.jobs.schedule(&app, uid, work, now()) {
                    return Err(CallError::Failed("too much work".into()));
                }
                store.keep()
            }),
            CancelWork::ID => dispatch::<CancelWork>(request, |id| {
                let mut store = locked(&store);
                if store.jobs.cancel(uid, id) {
                    store.keep()?;
                }
                Ok(())
            }),
            TakeWork::ID => dispatch::<TakeWork>(request, |()| {
                let has = known(&store);
                Ok(locked(&store).jobs.take(uid, now(), has))
            }),
            FinishWork::ID => dispatch::<FinishWork>(request, |(id, done)| {
                let mut store = locked(&store);
                if store.jobs.finish(uid, id, done, now()) {
                    store.keep()?;
                }
                Ok(())
            }),
            _ => dispatch::<WatchWork>(request, |()| Ok(changes.version())),
        }
    })
}
