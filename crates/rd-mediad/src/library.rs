//! What is in the library, and what of it has still to be read. No files are touched here.

use rd_interfaces::index::Entry;
use rd_interfaces::media::{Details, Item, Kind};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};

/// The names of pictures that can be decoded.
const PICTURES: [&str; 4] = ["bmp", "jpeg", "jpg", "png"];
/// The names of files the audio service can play.
const SOUNDS: [&str; 17] = [
    "aac", "aif", "aiff", "caf", "flac", "m4a", "m4b", "mka", "mp1", "mp2", "mp3", "mp4", "oga",
    "ogg", "opus", "wav", "webm",
];

/// What the file's name says it is.
pub fn kind_of(path: &str) -> Option<Kind> {
    let (_, extension) = path.rsplit_once('.')?;
    let is = |names: &[&str]| names.iter().any(|n| extension.eq_ignore_ascii_case(n));
    if is(&PICTURES) {
        Some(Kind::Picture)
    } else {
        is(&SOUNDS).then_some(Kind::Sound)
    }
}

/// What reading a file found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Read {
    pub title: Option<String>,
    /// [`Details::Unknown`] for a file that could not be read, which is not tried again until it
    /// changes.
    pub details: Details,
}

impl Read {
    pub const FAILED: Self = Self {
        title: None,
        details: Details::Unknown,
    };
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Known {
    size: u64,
    changed: u64,
    /// `None` until the file has been read.
    read: Option<Read>,
}

#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Library {
    files: BTreeMap<String, Known>,
}

impl Library {
    /// Reads what [`Library::save`] wrote. Anything else gives an empty library, which is then
    /// read again from the files.
    pub fn load(saved: &[u8]) -> Self {
        postcard::from_bytes(saved).unwrap_or_default()
    }

    pub fn save(&self) -> Vec<u8> {
        postcard::to_allocvec(self).unwrap_or_default()
    }

    /// Takes in what the index now holds: every file there is. Says whether anything differs.
    pub fn update(&mut self, entries: &[Entry]) -> bool {
        let mut found = BTreeMap::new();
        for entry in entries {
            if entry.folder || kind_of(&entry.path).is_none() {
                continue;
            }
            let known = self
                .files
                .get(&entry.path)
                .filter(|k| (k.size, k.changed) == (entry.size, entry.changed));
            found.insert(
                entry.path.clone(),
                Known {
                    size: entry.size,
                    changed: entry.changed,
                    read: known.and_then(|k| k.read.clone()),
                },
            );
        }
        let differs = found != self.files;
        self.files = found;
        differs
    }

    /// A file still to be read.
    pub fn unread(&self) -> Option<&str> {
        let unread = self.files.iter().find(|(_, k)| k.read.is_none());
        unread.map(|(path, _)| path.as_str())
    }

    pub fn set(&mut self, path: &str, read: Read) {
        if let Some(known) = self.files.get_mut(path) {
            known.read = Some(read);
        }
    }

    pub fn len(&self) -> usize {
        self.files.len()
    }

    /// The items of a kind, by path.
    pub fn items(&self, kind: Kind) -> impl Iterator<Item = Item> + '_ {
        self.files
            .iter()
            .filter(move |(path, _)| kind_of(path) == Some(kind))
            .map(|(path, known)| {
                let title = known.read.as_ref().and_then(|r| r.title.clone());
                let details = known.read.as_ref().map(|r| r.details.clone());
                Item {
                    path: path.clone(),
                    size: known.size,
                    changed: known.changed,
                    title: title.unwrap_or_else(|| name_of(path).to_owned()),
                    details: details.unwrap_or(Details::Unknown),
                }
            })
    }

    /// The name under which the thumbnail of this file, as it is now, is kept. `None` for a file
    /// that is not in the library.
    pub fn thumbnail_name(&self, path: &str) -> Option<String> {
        let known = self.files.get(path)?;
        let mut hasher = DefaultHasher::new();
        (path, known.size, known.changed).hash(&mut hasher);
        Some(format!("{:016x}.bmp", hasher.finish()))
    }

    /// Every name [`Library::thumbnail_name`] gives, so that the others can be removed.
    pub fn thumbnail_names(&self) -> impl Iterator<Item = String> + '_ {
        self.files.keys().filter_map(|p| self.thumbnail_name(p))
    }
}

/// The file's name without its ending.
fn name_of(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.rsplit_once('.').map_or(name, |(name, _)| name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(path: &str, size: u64) -> Entry {
        Entry {
            path: path.into(),
            folder: false,
            size,
            changed: 1,
        }
    }

    #[test]
    fn only_new_and_changed_files_are_read_again() {
        let mut library = Library::default();
        let files = [
            entry("/shared/a.PNG", 1),
            entry("/shared/b.mp3", 2),
            entry("/shared/notes.txt", 3),
        ];
        assert!(library.update(&files));
        assert_eq!(library.len(), 2);
        assert!(!library.update(&files));

        let read = Read {
            title: Some("Song".into()),
            details: Details::Unknown,
        };
        library.set("/shared/b.mp3", read);
        library.set("/shared/a.PNG", Read::FAILED);
        assert_eq!(library.unread(), None);
        let sound = library.items(Kind::Sound).next().unwrap();
        assert_eq!(sound.title, "Song");
        assert_eq!(library.items(Kind::Picture).next().unwrap().title, "a");

        let kept = Library::load(&library.save());
        assert_eq!(kept, library);
        assert_eq!(Library::load(b"damaged"), Library::default());

        let name = library.thumbnail_name("/shared/a.PNG");
        assert!(library.update(&[entry("/shared/a.PNG", 9)]));
        assert_eq!(library.unread(), Some("/shared/a.PNG"));
        assert_ne!(library.thumbnail_name("/shared/a.PNG"), name);
        assert_eq!(library.thumbnail_name("/shared/b.mp3"), None);
    }
}
