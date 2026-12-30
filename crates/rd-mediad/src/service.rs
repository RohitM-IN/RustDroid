//! Follows the index in one thread, reading what is new a file at a time, and answers from what
//! it has so far.

use crate::cache;
use crate::library::{Library, Read, kind_of};
use crate::read;
use nix::libc;
use rd_interfaces::ids;
use rd_interfaces::index;
use rd_interfaces::media::{Item, Kind, List, NAME, Page, Small, Thumbnail, Watch};
use rd_ipc_core::{CallError, Method, dispatch};
use rd_service::{Changes, Error, connect};
use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const DATA: &str = "/data/rd-mediad";
/// Where each of the folders applications know by one name really is.
const PLACES: [(&str, &str); 2] = [("/shared/", "/data/shared"), ("/sdcard/", "/sdcard")];
/// How often the index is looked at when there is nothing to read.
const IDLE: Duration = Duration::from_millis(500);
/// How often what has been read so far is told while there is more.
const TELL: Duration = Duration::from_millis(500);
/// Bytes of items in one reply, well within a message.
const PAGE: usize = 48 * 1024;
/// Bytes of thumbnails kept, some 2500 of them.
const MOST_KEPT: u64 = 32 << 20;

struct Shared {
    library: Mutex<(u64, Library)>,
    /// Held while a file is read, so that the one marked is the only one.
    reading: Mutex<()>,
    changes: Changes,
    /// Bytes of thumbnails kept, or more where some have since been removed.
    taken: Mutex<u64>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Shared {
    fn tell(&self) {
        let mut library = lock(&self.library);
        library.0 += 1;
        self.changes.set(library.0);
    }

    fn save(&self) {
        let saved = lock(&self.library).1.save();
        if let Err(error) = write(&format!("{DATA}/library"), &saved) {
            println!("[MEDIA] cannot keep the library: {error}");
        }
    }

    /// Runs `with` on a file from elsewhere, with its path noted: should reading it end this
    /// service, the next one leaves the file alone.
    fn guarded<T>(&self, path: &str, with: impl FnOnce() -> T) -> T {
        let _one = lock(&self.reading);
        let marker = format!("{DATA}/reading");
        // Not forced to the disk: it is for when this service ends, not for a power loss.
        if let Err(error) = fs::write(&marker, path) {
            println!("[MEDIA] cannot note what is read: {error}");
        }
        let done = with();
        let _ = fs::remove_file(marker);
        done
    }
}

/// Written through a temporary file, so that a power loss leaves the old one or the new.
fn write(path: &str, bytes: &[u8]) -> io::Result<()> {
    let temporary = format!("{path}.tmp");
    let mut file = File::create(&temporary)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    fs::rename(temporary, path)
}

fn thumbnails() -> PathBuf {
    Path::new(DATA).join("thumbnails")
}

/// Counts a thumbnail just kept, and makes room if there is now too much.
fn count(shared: &Shared, size: usize) {
    let mut taken = lock(&shared.taken);
    *taken += size as u64;
    if *taken > MOST_KEPT {
        match cache::trim(&thumbnails(), MOST_KEPT) {
            Ok(left) => *taken = left,
            Err(error) => println!("[MEDIA] cannot remove old thumbnails: {error}"),
        }
    }
}

/// Opens a file of the library for reading. Applications can write where these are, so what is
/// opened must be a plain file that is really there, not a link leading elsewhere.
fn open(path: &str) -> Option<File> {
    let (place, real) = PLACES.iter().find(|(name, _)| path.starts_with(name))?;
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(Path::new(real).join(&path[place.len()..]))
        .ok()?;
    let opened = fs::read_link(format!("/proc/self/fd/{}", file.as_raw_fd())).ok()?;
    let plain = file.metadata().is_ok_and(|m| m.is_file());
    (plain && opened.starts_with(real)).then_some(file)
}

/// Every file the index holds, and the version they are of.
fn indexed() -> Result<(u64, Vec<index::Entry>), Error> {
    let mut client = connect(index::NAME)?;
    'whole: loop {
        let mut entries = Vec::new();
        let (mut from, mut version) = (0, None);
        loop {
            let page = client.invoke::<index::List>(&from)?;
            // Begun again if something changes part way.
            if *version.get_or_insert(page.version) != page.version {
                continue 'whole;
            }
            entries.extend(page.entries);
            match page.next {
                Some(next) => from = next,
                None => return Ok((page.version, entries)),
            }
        }
    }
}

/// Removes the thumbnails of files that have gone or changed.
fn prune(shared: &Shared) {
    let kept: HashSet<String> = lock(&shared.library).1.thumbnail_names().collect();
    let Ok(entries) = fs::read_dir(format!("{DATA}/thumbnails")) else {
        return;
    };
    for entry in entries.flatten() {
        if !kept.contains(entry.file_name().to_string_lossy().as_ref()) {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// Keeps the library as the index is, and reads what is unread.
fn follow(shared: &Shared) -> ! {
    let mut watch = rd_service::Watch::<index::Watch>::new();
    let mut seen = None;
    let mut told = Instant::now();
    // Whether something has been read and not yet told and kept.
    let mut unsaved = false;
    loop {
        let version = watch.version();
        if version.is_some() && version != seen {
            match indexed() {
                Ok((version, entries)) => {
                    seen = Some(version);
                    if lock(&shared.library).1.update(&entries) {
                        shared.tell();
                        shared.save();
                        prune(shared);
                    }
                }
                Err(error) => println!("[MEDIA] cannot read the index: {error}"),
            }
        }
        let next = lock(&shared.library).1.unread().map(str::to_owned);
        if let Some(path) = &next
            && let Some(kind) = kind_of(path)
        {
            let read = shared.guarded(path, || {
                open(path).map_or(Read::FAILED, |file| read::details(file, kind))
            });
            lock(&shared.library).1.set(path, read);
            unsaved = true;
        }
        let done = next.is_none();
        if unsaved && (done || told.elapsed() >= TELL) {
            shared.tell();
            shared.save();
            told = Instant::now();
            unsaved = false;
            if done {
                println!("[MEDIA] {} items read", lock(&shared.library).1.len());
            }
        }
        if done {
            thread::sleep(IDLE);
        }
    }
}

fn page(version: u64, library: &Library, kind: Kind, from: u32) -> Page {
    let mut items: Vec<Item> = Vec::new();
    let (mut room, mut next) = (PAGE, None);
    for (at, item) in library.items(kind).enumerate().skip(from as usize) {
        // More than its texts, to allow for its numbers.
        let size = item.path.len() + item.title.len() + 600;
        if size > room && !items.is_empty() {
            next = Some(at as u32);
            break;
        }
        room = room.saturating_sub(size);
        items.push(item);
    }
    Page {
        version,
        items,
        next,
    }
}

/// The thumbnail of a file of the library as a JPEG, made the first time it is asked for. Empty
/// if it has none, which is kept too. `None` for a file that is not in the library.
fn thumbnail_of(shared: &Shared, path: &str) -> Option<Vec<u8>> {
    let name = lock(&shared.library).1.thumbnail_name(path)?;
    let kind = kind_of(path)?;
    let cache = format!("{DATA}/thumbnails/{name}");
    Some(fs::read(&cache).unwrap_or_else(|_| {
        let made = shared.guarded(path, || {
            let picture = read::thumbnail(open(path)?, kind)?;
            picture.encode_jpeg()
        });
        let made = made.unwrap_or_default();
        if let Err(error) = write(&cache, &made) {
            println!("[MEDIA] cannot keep a thumbnail: {error}");
        } else {
            count(shared, made.len());
        }
        made
    }))
}

/// Writes the thumbnail into the memory file the caller sent.
fn thumbnail(shared: &Shared, path: &str, mut files: Vec<OwnedFd>) -> Result<Small, CallError> {
    let mut file = File::from(files.pop().ok_or(CallError::InvalidArguments)?);
    // Writing to a pipe or a socket could wait for ever.
    if !file.metadata().is_ok_and(|m| m.is_file()) {
        return Err(CallError::InvalidArguments);
    }
    let Some(made) = thumbnail_of(shared, path) else {
        return Ok(Small::Unknown);
    };
    if made.is_empty() {
        return Ok(Small::None);
    }
    file.write_all(&made)
        .map_err(|e| CallError::Failed(e.to_string()))?;
    Ok(Small::Written)
}

/// The library kept from last time. A file that was being read when the service ended is taken
/// to have ended it.
fn restore() -> io::Result<Library> {
    fs::create_dir_all(format!("{DATA}/thumbnails"))?;
    let mut library = Library::load(&fs::read(format!("{DATA}/library")).unwrap_or_default());
    let marker = format!("{DATA}/reading");
    if let Ok(path) = fs::read_to_string(&marker) {
        println!("[MEDIA] left unread, as reading it did not end well: {path}");
        library.set(&path, Read::FAILED);
        if let Some(name) = library.thumbnail_name(&path) {
            write(&format!("{DATA}/thumbnails/{name}"), &[])?;
        }
        write(&format!("{DATA}/library"), &library.save())?;
        fs::remove_file(marker)?;
    }
    Ok(library)
}

pub fn run() -> io::Result<()> {
    // So that a restarted service never repeats a version.
    let version = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |age| age.as_nanos() as u64);
    let shared = Arc::new(Shared {
        library: Mutex::new((version, restore()?)),
        reading: Mutex::new(()),
        changes: Changes::new(version),
        taken: Mutex::new(cache::trim(&thumbnails(), MOST_KEPT)?),
    });
    let following = Arc::clone(&shared);
    thread::spawn(move || follow(&following));

    let changes = shared.changes.clone();
    rd_service::publish_watched::<Watch, _>(NAME, changes, move |peer, request, files| {
        if !rd_service::is_system(peer.uid) && !rd_service::in_group(peer.pid, ids::SHARED_FILES) {
            return Err(CallError::PermissionDenied);
        }
        match request.method {
            Watch::ID => dispatch::<Watch>(request, |()| Ok(lock(&shared.library).0)),
            List::ID => dispatch::<List>(request, |(kind, from)| {
                let library = lock(&shared.library);
                Ok(page(library.0, &library.1, kind, from))
            }),
            _ => dispatch::<Thumbnail>(request, |path| thumbnail(&shared, &path, files)),
        }
    })
}
