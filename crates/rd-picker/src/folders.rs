//! Listing the shared folder and the SD card, and copying a file out of or into them.
//!
//! Applications can write there, so a name may be swapped for a link leading elsewhere at any
//! moment: every folder is opened first and checked to be inside its place, and no link is
//! followed out of it.

use nix::libc;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// The places to choose from: what they are called, and where they are.
pub const PLACES: [(&str, &str); 2] = [("Shared", "/data/shared"), ("SD card", "/sdcard")];
/// The most one copy may take.
const MOST: u64 = 512 << 20;
/// The most entries of one folder that are listed.
const LISTED: usize = 2000;

/// A folder: a place, and the way down from it.
#[derive(Clone, PartialEq)]
pub struct Spot {
    pub place: usize,
    pub below: Vec<String>,
}

#[derive(Clone, PartialEq)]
pub struct Entry {
    pub name: String,
    pub folder: bool,
    pub size: u64,
}

/// The places there are on this device.
pub fn places() -> Vec<usize> {
    (0..PLACES.len())
        .filter(|&at| fs::read_dir(PLACES[at].1).is_ok())
        .collect()
}

/// A name of one file, which leads nowhere and is not hidden.
pub fn plain(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('.') && !name.contains(['/', '\\', '\0'])
}

/// The folder, held open so that it stays the one that was checked.
fn folder(spot: &Spot) -> io::Result<(File, PathBuf)> {
    let root = PLACES[spot.place].1;
    let mut path = PathBuf::from(root);
    path.extend(&spot.below);
    let held = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
        .open(path)?;
    let through = PathBuf::from(format!("/proc/self/fd/{}", held.as_raw_fd()));
    if !fs::read_link(&through)?.starts_with(root) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok((held, through))
}

/// Folders, then the files with one of the endings, each by name. Links are left out.
pub fn list(spot: &Spot, endings: &[String]) -> io::Result<Vec<Entry>> {
    let (_held, path) = folder(spot)?;
    let mut entries: Vec<Entry> = fs::read_dir(path)?
        .filter_map(Result::ok)
        .filter_map(|found| {
            let name = found.file_name().into_string().ok()?;
            let kind = found.file_type().ok()?;
            let wanted = kind.is_dir() || kind.is_file() && ends_with(&name, endings);
            (plain(&name) && wanted).then(|| Entry {
                folder: kind.is_dir(),
                size: found.metadata().map_or(0, |m| m.len()),
                name,
            })
        })
        .take(LISTED)
        .collect();
    entries.sort_by_key(|e| (!e.folder, e.name.to_lowercase()));
    Ok(entries)
}

fn ends_with(name: &str, endings: &[String]) -> bool {
    let ending = Path::new(name).extension().and_then(|e| e.to_str());
    endings.is_empty()
        || ending.is_some_and(|found| endings.iter().any(|e| e.eq_ignore_ascii_case(found)))
}

/// Copies all of `from`, unless it is more than one copy may take.
fn copy(from: &mut impl Read, to: &mut impl Write) -> io::Result<()> {
    if io::copy(&mut from.take(MOST + 1), to)? > MOST {
        return Err(io::ErrorKind::FileTooLarge.into());
    }
    Ok(())
}

/// Puts the file called `name` into the application's file.
pub fn read(spot: &Spot, name: &str, mut to: &File) -> io::Result<()> {
    let (_held, path) = folder(spot)?;
    let mut from = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path.join(name))?;
    if !plain(name) || !from.metadata()?.is_file() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    to.set_len(0)?;
    to.rewind()?;
    copy(&mut from, &mut to)
}

/// `name`, or the first of `name 2`, `name 3` and so on that is not taken, before its ending.
fn numbered(name: &str, at: u32) -> String {
    let path = Path::new(name);
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or(name);
    match path.extension().and_then(|e| e.to_str()) {
        _ if at < 2 => name.to_owned(),
        Some(ending) => format!("{stem} {at}.{ending}"),
        None => format!("{stem} {at}"),
    }
}

/// Keeps the application's file in the folder, without replacing anything, and says under what
/// name. It appears there only once it is complete.
pub fn keep(spot: &Spot, name: &str, mut from: &File) -> io::Result<String> {
    let (_held, path) = folder(spot)?;
    // Its own for each copy, as two may be under way.
    static PARTS: AtomicU32 = AtomicU32::new(0);
    let part = PARTS.fetch_add(1, Ordering::Relaxed);
    let part = path.join(format!(".rd-picker-{}-{part}", std::process::id()));
    // Left behind if the device lost power halfway.
    let _ = fs::remove_file(&part);
    let written = (|| {
        let mut to = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o664)
            .open(&part)?;
        from.rewind()?;
        copy(&mut from, &mut to)?;
        to.sync_all()?;
        let free = (1..1000)
            .map(|at| numbered(name, at))
            .find(|n| fs::symlink_metadata(path.join(n)).is_err())
            .ok_or(io::ErrorKind::AlreadyExists)?;
        fs::rename(&part, path.join(&free))?;
        Ok(free)
    })();
    if written.is_err() {
        let _ = fs::remove_file(&part);
    }
    written
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_lead_nowhere_and_a_taken_one_is_numbered() {
        for name in ["", ".", "..", ".a", "a/b", "a\\b", "/a"] {
            assert!(!plain(name), "{name}");
        }
        assert!(plain("Note 1.txt"));
        assert_eq!(numbered("a.txt", 1), "a.txt");
        assert_eq!(numbered("a.txt", 2), "a 2.txt");
        assert_eq!(numbered("a", 3), "a 3");
    }

    #[test]
    fn only_the_endings_asked_for_are_offered() {
        let text = ["txt".to_owned()];
        assert!(ends_with("a.TXT", &text));
        assert!(!ends_with("a.png", &text) && !ends_with("txt", &text));
        assert!(ends_with("a.png", &[]));
    }
}
