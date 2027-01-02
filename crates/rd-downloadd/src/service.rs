//! Answers applications, fetches what is queued and says how far it has got.

use crate::queue::{Entry, Queue, unused};
use rd_http::Failure;
use rd_interfaces::downloads::{Cancel, Enqueue, List, NAME, Watch};
use rd_interfaces::notifications::{self, Notification};
use rd_interfaces::{ids, network, packages, permissions};
use rd_ipc_core::{CallError, Method, dispatch};
use rd_service::{Changes, Error, connect};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const DIRECTORY: &str = "/data/rd-downloadd";
const FOLDER: &str = "/data/shared/Download";
const TICK: Duration = Duration::from_millis(500);
/// How often it looks for applications that are gone or may no longer use the network.
const TIDY: Duration = Duration::from_secs(3);
/// How often progress is told at most.
const TELL: Duration = Duration::from_secs(1);
/// What is left free on the data partition.
const RESERVE: u64 = 256 << 20;
/// How much is fetched between looks at the room there is.
const LOOK: u64 = 4 << 20;

#[derive(Clone)]
struct Downloads {
    queue: Arc<Mutex<Queue>>,
    changes: Changes,
}

fn now() -> u64 {
    let passed = SystemTime::now().duration_since(UNIX_EPOCH);
    passed.map_or(0, |passed| passed.as_millis() as u64)
}

/// Where what there is of one is kept until it is whole.
fn part(id: u32) -> PathBuf {
    Path::new(FOLDER).join(format!(".{id}.part"))
}

/// The shared folder belongs to applications too, so one may have put a link in its place.
fn folder() -> io::Result<()> {
    match fs::create_dir(FOLDER) {
        Ok(()) => fs::set_permissions(FOLDER, fs::Permissions::from_mode(0o2770))?,
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(e),
    }
    if !fs::symlink_metadata(FOLDER)?.is_dir() {
        return Err(io::Error::other("Download is not a folder"));
    }
    Ok(())
}

fn room() -> u64 {
    let free = rustix::fs::statvfs(FOLDER);
    free.map_or(0, |s| s.f_bavail.saturating_mul(s.f_frsize))
}

fn installed() -> Result<Vec<packages::Installed>, Error> {
    Ok(connect(packages::NAME)?.invoke::<packages::List>(&())?)
}

/// Whether the application may use the network now.
fn may_use_network(app: &packages::Installed) -> Result<bool, Error> {
    let ask = (app.uid, permissions::INTERNET.to_owned());
    Ok(app.internet && connect(permissions::NAME)?.invoke::<permissions::Check>(&ask)?)
}

fn online() -> bool {
    let found = connect(network::NAME).and_then(|mut n| Ok(n.invoke::<network::Interfaces>(&())?));
    found.is_ok_and(|all| {
        all.iter()
            .any(|i| i.up && i.name != "lo" && i.address.is_some())
    })
}

fn proxy() -> Option<network::Proxy> {
    let mut service = connect(network::NAME).ok()?;
    service.invoke::<network::ActiveProxy>(&()).ok()?
}

/// A count of bytes, to be read.
fn amount(bytes: u64) -> String {
    match bytes {
        0..1_000_000 => format!("{} kB", bytes / 1_000),
        _ => format!("{:.1} MB", bytes as f64 / 1e6),
    }
}

/// Shows or replaces the notification of one. Not shown is not an error: the user may have
/// turned the application's off.
fn tell(entry: &Entry) {
    let text = match &entry.ended {
        Some(why) if why.is_empty() => "Download complete".to_owned(),
        Some(why) => format!("Download failed: {why}"),
        None if !entry.running => "Waiting to download".to_owned(),
        None => match entry.size {
            Some(size) => format!("{} of {}", amount(entry.done), amount(size)),
            None => amount(entry.done),
        },
    };
    let ongoing = entry.ended.is_none();
    let notice = Notification {
        actions: Vec::new(),
        app: entry.app.clone(),
        name: entry.app_name.clone(),
        uid: ids::DOWNLOADS,
        id: entry.id,
        title: entry.name.clone(),
        text,
        ongoing,
        progress: entry.percent().filter(|_| ongoing),
    };
    let _ = connect(notifications::NAME)
        .and_then(|mut n| Ok(n.invoke::<notifications::PostFor>(&notice)?));
}

fn withdraw(id: u32) {
    let _ = connect(notifications::NAME)
        .and_then(|mut n| Ok(n.invoke::<notifications::Dismiss>(&(ids::DOWNLOADS, id))?));
}

impl Downloads {
    fn queue(&self) -> MutexGuard<'_, Queue> {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Writes through a temporary file, so that power loss leaves the old or the new contents.
    fn save(&self, queue: &Queue) -> io::Result<()> {
        let path = Path::new(DIRECTORY).join("queue");
        let temporary = path.with_extension("tmp");
        let mut file = File::create(&temporary)?;
        file.write_all(queue.serialize().as_bytes())?;
        file.sync_all()?;
        fs::rename(&temporary, path)
    }

    /// Changes one, keeps it and announces it. `None` if it has been cancelled meanwhile.
    fn change(&self, id: u32, change: impl FnOnce(&mut Entry)) -> Option<Entry> {
        let mut queue = self.queue();
        let entry = queue.get(id)?;
        change(entry);
        let entry = entry.clone();
        if let Err(error) = self.save(&queue) {
            println!("[DOWNLOAD] cannot save: {error}");
        }
        self.changes.changed();
        Some(entry)
    }

    fn cancel(&self, id: u32) -> Result<(), CallError> {
        let mut queue = self.queue();
        let Some(entry) = queue.remove(id) else {
            return Ok(());
        };
        if entry.ended.is_none() {
            let _ = fs::remove_file(part(id));
            println!("[DOWNLOAD] cancelled {}", entry.name);
        }
        let saved = self.save(&queue);
        drop(queue);
        withdraw(id);
        self.changes.changed();
        saved.map_err(|e| CallError::Failed(format!("not saved: {e}")))
    }

    /// Fetches what is left of one. `Ok` once the file is in the folder, or it was cancelled.
    fn fetch(&self, mut entry: Entry) -> Result<(), Failure> {
        let id = entry.id;
        let disk = |e: io::Error| Failure::Refused(e.to_string());
        folder().map_err(disk)?;
        let part = part(id);
        let there = fs::symlink_metadata(&part).map_or(0, |found| found.len());
        let validator = entry.validator.clone().filter(|_| there > 0);
        let after = validator.as_deref().map(|validator| (there, validator));
        let mut reply = rd_http::open(&entry.url, proxy().as_ref(), after)?;

        let full = || Failure::Refused("there is no room for it".into());
        if reply
            .size
            .is_some_and(|size| size - reply.from > room().saturating_sub(RESERVE))
        {
            return Err(full());
        }
        // Neither follows a link an application may have put there.
        let mut options = OpenOptions::new();
        options
            .write(true)
            .custom_flags(nix::libc::O_NOFOLLOW)
            .mode(0o660);
        if reply.from == 0 {
            let _ = fs::remove_file(&part);
            options.create_new(true);
        } else {
            options.append(true);
            println!("[DOWNLOAD] resumed {} at {}", entry.name, reply.from);
        }
        let mut file = options.open(&part).map_err(disk)?;

        let mut done = reply.from;
        let (size, validator) = (reply.size, reply.validator.clone());
        let Some(changed) = self.change(id, |e| {
            (e.done, e.size, e.validator) = (done, size, validator);
        }) else {
            let _ = fs::remove_file(&part);
            return Ok(());
        };
        entry = changed;
        tell(&entry);

        let mut buffer = vec![0; 64 * 1024];
        let (mut told, mut looked) = (Instant::now(), done);
        loop {
            let read = reply.body.read(&mut buffer);
            let read = read.map_err(|e| Failure::Broken(e.to_string()))?;
            if read == 0 {
                break;
            }
            file.write_all(&buffer[..read]).map_err(disk)?;
            done += read as u64;
            if done - looked >= LOOK {
                looked = done;
                if room() < RESERVE {
                    return Err(full());
                }
            }
            let mut queue = self.queue();
            let Some(found) = queue.get(id) else {
                drop(queue);
                let _ = fs::remove_file(&part);
                return Ok(());
            };
            (found.done, found.failures) = (done, 0);
            if told.elapsed() >= TELL {
                entry = found.clone();
                drop(queue);
                told = Instant::now();
                self.changes.changed();
                tell(&entry);
            }
        }
        file.sync_all().map_err(disk)?;
        self.finish(id, &part).map_err(disk)
    }

    /// Gives a whole file its name, replacing none there is.
    fn finish(&self, id: u32, part: &Path) -> io::Result<()> {
        let mut queue = self.queue();
        let Some(entry) = queue.get(id) else {
            return fs::remove_file(part);
        };
        let at = |name: &str| Path::new(FOLDER).join(name);
        let name = unused(&entry.name, |name| fs::symlink_metadata(at(name)).is_ok());
        // Unlike renaming, linking fails if the name has been taken since.
        fs::hard_link(part, at(&name))?;
        fs::remove_file(part)?;
        entry.name = name;
        entry.size = Some(entry.done);
        (entry.ended, entry.running) = (Some(String::new()), false);
        let entry = entry.clone();
        self.save(&queue)?;
        drop(queue);
        println!("[DOWNLOAD] saved {} ({} bytes)", entry.name, entry.done);
        self.changes.changed();
        tell(&entry);
        Ok(())
    }

    fn run_one(&self, entry: Entry) {
        let id = entry.id;
        println!("[DOWNLOAD] started {} for {}", entry.name, entry.app);
        let Err(failure) = self.fetch(entry) else {
            return;
        };
        println!("[DOWNLOAD] {id} stopped: {}", failure.why());
        let ended = match &failure {
            Failure::Refused(why) => {
                let _ = fs::remove_file(part(id));
                self.change(id, |e| {
                    (e.ended, e.running) = (Some(why.clone()), false);
                })
            }
            Failure::Broken(why) => {
                let mut queue = self.queue();
                // Losing the network does not count against it.
                if online() {
                    queue.retry(id, why, now());
                } else if let Some(entry) = queue.get(id) {
                    (entry.running, entry.after) = (false, 0);
                }
                let entry = queue.get(id).cloned();
                let _ = self.save(&queue);
                self.changes.changed();
                entry
            }
        };
        if let Some(entry) = ended {
            if entry.ended.is_some() {
                let _ = fs::remove_file(part(id));
            }
            tell(&entry);
        }
    }

    /// Starts those whose turn it is, and drops those of applications that may no longer have
    /// them.
    fn keep(&self) {
        let mut tidied = Instant::now();
        loop {
            thread::sleep(TICK);
            let unfinished = self.queue().entries().iter().any(|e| e.ended.is_none());
            if tidied.elapsed() >= TIDY {
                tidied = Instant::now();
                self.tidy();
            }
            if !unfinished || !online() {
                continue;
            }
            let due = self.queue().start(now());
            for entry in due {
                let downloads = self.clone();
                thread::spawn(move || downloads.run_one(entry));
            }
        }
    }

    fn tidy(&self) {
        let entries = self.queue().entries().to_vec();
        if entries.is_empty() {
            return;
        }
        let Ok(installed) = installed() else { return };
        for entry in entries {
            let app = installed
                .iter()
                .find(|a| a.id == entry.app && a.uid == entry.uid);
            let allowed = match app {
                None => false,
                Some(app) if entry.ended.is_none() => may_use_network(app).unwrap_or(true),
                Some(_) => true,
            };
            if !allowed {
                let _ = self.cancel(entry.id);
            }
        }
    }
}

pub fn run() -> io::Result<()> {
    let queue = match fs::read_to_string(Path::new(DIRECTORY).join("queue")) {
        Ok(text) => Queue::parse(&text).unwrap_or_else(|why| {
            println!("[DOWNLOAD] the queue cannot be read: {why}");
            Queue::default()
        }),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Queue::default(),
        Err(e) => return Err(e),
    };
    // A version that a restarted service will not repeat.
    let downloads = Downloads {
        queue: Arc::new(Mutex::new(queue)),
        changes: Changes::new(now()),
    };
    let keeper = downloads.clone();
    thread::spawn(move || keeper.keep());

    let changes = downloads.changes.clone();
    let announced = changes.clone();
    rd_service::publish_watched::<Watch, _>(NAME, announced, move |peer, request, _| {
        let uid = peer.uid;
        let system = rd_service::is_system(uid);
        if !system && uid < ids::FIRST_APP {
            return Err(CallError::PermissionDenied);
        }
        match request.method {
            Enqueue::ID => dispatch::<Enqueue>(request, |(url, name)| {
                let failed = |e: Error| CallError::Failed(e.to_string());
                let found = installed().map_err(failed)?;
                let app = found.into_iter().find(|a| a.uid == uid);
                let app = app.ok_or(CallError::PermissionDenied)?;
                if !may_use_network(&app).map_err(failed)? {
                    return Err(CallError::PermissionDenied);
                }
                let mut queue = downloads.queue();
                let added = queue.add((&app.id, &app.name, uid), &url, &name);
                let id = added.map_err(|why| CallError::Failed(why.into()))?;
                let saved = downloads.save(&queue);
                saved.map_err(|e| CallError::Failed(format!("not saved: {e}")))?;
                let entry = queue.get(id).cloned();
                drop(queue);
                downloads.changes.changed();
                if let Some(entry) = entry {
                    tell(&entry);
                }
                Ok(id)
            }),
            List::ID => dispatch::<List>(request, |()| {
                let queue = downloads.queue();
                let mine = queue.entries().iter().filter(|e| system || e.uid == uid);
                Ok(mine.map(Entry::shown).collect())
            }),
            Cancel::ID => dispatch::<Cancel>(request, |id| {
                let theirs = downloads.queue().get(id).map(|e| e.uid);
                if !system && theirs.is_some_and(|theirs| theirs != uid) {
                    return Err(CallError::PermissionDenied);
                }
                downloads.cancel(id)
            }),
            _ => dispatch::<Watch>(request, |()| Ok(changes.version())),
        }
    })
}
