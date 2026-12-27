//! What Files does on disk: listing, searching, names and the recycle bin.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// Where each place is.
#[derive(Clone, PartialEq)]
pub struct Roots {
    pub shared: PathBuf,
    pub card: PathBuf,
    pub system: PathBuf,
}

impl Default for Roots {
    fn default() -> Self {
        Self {
            shared: "/shared".into(),
            card: "/sdcard".into(),
            system: "/system".into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Root {
    Shared,
    Card,
    System,
}

impl Root {
    pub const ALL: [Self; 3] = [Self::Shared, Self::Card, Self::System];
    /// Those whose files can be changed.
    pub const YOURS: [Self; 2] = [Self::Shared, Self::Card];

    pub fn name(self) -> &'static str {
        match self {
            Self::Shared => "Shared",
            Self::Card => "SD card",
            Self::System => "System",
        }
    }

    pub fn read_only(self) -> bool {
        self == Self::System
    }
}

impl Roots {
    pub fn dir(&self, root: Root) -> &Path {
        match root {
            Root::Shared => &self.shared,
            Root::Card => &self.card,
            Root::System => &self.system,
        }
    }

    pub fn has(&self, root: Root) -> bool {
        self.dir(root).is_dir()
    }

    /// The place `path` is in, and the way to it from there.
    pub fn locate(&self, path: &Path) -> Option<(Root, PathBuf)> {
        Root::ALL.into_iter().find_map(|root| {
            let rest = path.strip_prefix(self.dir(root)).ok()?;
            Some((root, rest.to_owned()))
        })
    }

    /// `path` as the user knows it, such as "SD card / DCIM".
    pub fn describe(&self, path: &Path) -> String {
        let Some((root, rest)) = self.locate(path) else {
            return path.display().to_string();
        };
        let mut text = root.name().to_owned();
        for part in rest.iter() {
            text = format!("{text} / {}", part.to_string_lossy());
        }
        text
    }
}

#[derive(Clone, PartialEq)]
pub struct Item {
    pub path: PathBuf,
    pub name: String,
    pub folder: bool,
    pub size: u64,
    /// Seconds since 1970.
    pub changed: u64,
}

impl Item {
    pub fn at(path: PathBuf) -> Option<Self> {
        let name = path.file_name()?.to_str()?.to_owned();
        let found = fs::symlink_metadata(&path).ok()?;
        let changed = found
            .modified()
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |age| age.as_secs());
        // A link shows the size of what it leads to, and is never gone into.
        let size = if found.is_symlink() {
            fs::metadata(&path).map_or(0, |found| found.len())
        } else {
            found.len()
        };
        Some(Self {
            path,
            name,
            folder: found.is_dir(),
            size,
            changed,
        })
    }

    pub fn indexed(entry: rd_sdk::Indexed) -> Option<Self> {
        let path = PathBuf::from(entry.path);
        Some(Self {
            name: path.file_name()?.to_str()?.to_owned(),
            path,
            folder: entry.folder,
            size: entry.size,
            changed: entry.changed,
        })
    }

    pub fn extension(&self) -> String {
        let after = self.name.rsplit_once('.').map_or("", |(_, after)| after);
        after.to_lowercase()
    }
}

/// Everything in `folder`, hidden or not, as it comes.
pub fn children(folder: &Path) -> Vec<Item> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    entries
        .filter_map(|entry| Item::at(entry.ok()?.path()))
        .collect()
}

/// What is in `folder`, folders first, without what is hidden.
pub fn list(folder: &Path) -> Vec<Item> {
    let mut items = children(folder);
    items.retain(|item| !item.name.starts_with('.'));
    items.sort_by_key(|item| (!item.folder, item.name.to_lowercase()));
    items
}

/// Everything below `folder`, as far as `most` entries.
pub fn walk(folder: &Path, most: usize, found: &mut Vec<Item>) {
    let mut waiting = vec![folder.to_owned()];
    while let Some(folder) = waiting.pop() {
        for item in list(&folder) {
            if found.len() >= most {
                return;
            }
            if item.folder {
                waiting.push(item.path.clone());
            }
            found.push(item);
        }
    }
}

/// How many files are at `path` and below, and their bytes.
pub fn total(path: &Path) -> (usize, u64) {
    let mut found = Vec::new();
    match Item::at(path.to_owned()) {
        Some(item) if item.folder => walk(path, 20_000, &mut found),
        Some(item) => found.push(item),
        None => {}
    }
    let files = found.iter().filter(|item| !item.folder);
    files.fold((0, 0), |(count, bytes), item| {
        (count + 1, bytes + item.size)
    })
}

/// Whether something can be called `name`.
pub fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 200
        && !name.starts_with('.')
        && !name.contains(['/', '\\', '\0'])
}

/// `folder/name`, with a number added if something there has that name already.
pub fn free(folder: &Path, name: &str) -> PathBuf {
    let (stem, extension) = match name.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() => (stem, format!(".{extension}")),
        _ => (name, String::new()),
    };
    let mut path = folder.join(name);
    let mut at = 2;
    while fs::symlink_metadata(&path).is_ok() {
        path = folder.join(format!("{stem} {at}{extension}"));
        at += 1;
    }
    path
}

/// Gives the item at `path` another name, never writing over anything.
pub fn rename(path: &Path, to: &str) -> io::Result<()> {
    let target = path.with_file_name(to);
    if target == path {
        return Ok(());
    }
    if !valid_name(to) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    if fs::symlink_metadata(&target).is_ok() {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    fs::rename(path, target)
}

/// The recycle bin of a place, hidden inside it so that nothing is copied to get there.
const BIN: &str = ".trash";
/// Beside each thing in the bin: the folder it came from, within its place.
const FROM: &str = ".from";

/// Puts the item at `path` in the recycle bin of its place.
pub fn discard(roots: &Roots, path: &Path) -> io::Result<()> {
    let (root, rest) = roots.locate(path).ok_or(io::ErrorKind::NotFound)?;
    let (Some(name), Some(parent)) = (path.file_name(), rest.parent()) else {
        return Err(io::ErrorKind::InvalidInput.into());
    };
    let bin = roots.dir(root).join(BIN);
    fs::create_dir_all(&bin)?;
    let mut at = 0u32;
    let slot = loop {
        let slot = bin.join(at.to_string());
        match fs::create_dir(&slot) {
            Ok(()) => break slot,
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => at += 1,
            Err(error) => return Err(error),
        }
    };
    fs::write(slot.join(FROM), parent.to_string_lossy().as_bytes())?;
    fs::rename(path, slot.join(name))
}

/// Everything in the recycle bins.
pub fn discarded(roots: &Roots) -> Vec<Item> {
    let mut items = Vec::new();
    for root in Root::YOURS {
        let Ok(slots) = fs::read_dir(roots.dir(root).join(BIN)) else {
            continue;
        };
        for slot in slots.flatten() {
            items.extend(list(&slot.path()));
        }
    }
    items.sort_by_key(|item| item.name.to_lowercase());
    items
}

/// Where the thing at `path`, in a bin, came from.
pub fn origin(roots: &Roots, path: &Path) -> Option<PathBuf> {
    let (root, _) = roots.locate(path)?;
    let from = fs::read_to_string(path.parent()?.join(FROM)).ok()?;
    let from = Path::new(&from);
    let plain = from
        .components()
        .all(|part| matches!(part, std::path::Component::Normal(_)));
    plain.then(|| roots.dir(root).join(from))
}

/// Takes the thing at `path` out of its bin, back to where it was.
pub fn restore(roots: &Roots, path: &Path) -> io::Result<()> {
    let folder = origin(roots, path).ok_or(io::ErrorKind::NotFound)?;
    let name = path.file_name().and_then(|name| name.to_str());
    let name = name.ok_or(io::ErrorKind::InvalidInput)?;
    fs::create_dir_all(&folder)?;
    fs::rename(path, free(&folder, name))?;
    remove_slot(path)
}

/// Removes what is left of the place in the bin that held `path`.
pub fn remove_slot(path: &Path) -> io::Result<()> {
    path.parent().map_or(Ok(()), fs::remove_dir_all)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Places of their own for one test.
    pub fn roots(name: &str) -> Roots {
        let base = std::env::temp_dir().join(format!("rd-files-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let roots = Roots {
            shared: base.join("shared"),
            card: base.join("card"),
            system: base.join("system"),
        };
        for root in Root::ALL {
            fs::create_dir_all(roots.dir(root)).unwrap();
        }
        roots
    }

    #[test]
    fn what_is_discarded_comes_back_without_writing_over() {
        let roots = roots("bin");
        let folder = roots.shared.join("a");
        fs::create_dir(&folder).unwrap();
        fs::write(folder.join("n.txt"), "old").unwrap();
        discard(&roots, &folder.join("n.txt")).unwrap();
        assert!(list(&folder).is_empty());
        assert_eq!(list(&roots.shared).len(), 1, "the bin is hidden");
        fs::write(folder.join("n.txt"), "new").unwrap();
        let held = discarded(&roots);
        assert_eq!(held.len(), 1);
        assert_eq!(origin(&roots, &held[0].path), Some(folder.clone()));
        restore(&roots, &held[0].path).unwrap();
        assert_eq!(fs::read_to_string(folder.join("n 2.txt")).unwrap(), "old");
        assert!(discarded(&roots).is_empty());
    }

    #[test]
    fn names_stay_in_their_folder() {
        for name in ["", ".a", "..", "a/b", "a\\b"] {
            assert!(!valid_name(name), "{name}");
        }
        assert!(valid_name("a b.txt"));
    }
}
