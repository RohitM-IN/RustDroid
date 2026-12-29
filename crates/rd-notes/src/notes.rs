//! The notes, and keeping each as a file.

use rd_sdk::nav::Stack;
use rd_sdk::{Device, Storage, Typed};
use std::time::{Duration, Instant};

pub(crate) const LONGEST: usize = 4000;
/// How long after a key the note is written: typing is not to wait on storage.
pub(crate) const PAUSE: Duration = Duration::from_millis(800);

#[derive(Clone, PartialEq)]
pub(crate) struct Note {
    pub(crate) number: u32,
    pub(crate) text: String,
}

#[derive(Clone, Copy, PartialEq, Default)]
pub(crate) enum Place {
    #[default]
    List,
    /// By its place in the list.
    Note(usize),
}

#[derive(Clone, PartialEq, Default)]
pub(crate) struct Notes {
    /// The newest first.
    pub(crate) notes: Vec<Note>,
    /// The list, and over it the note being written.
    pub(crate) places: Stack<Place>,
    /// The last thing that could not be saved.
    pub(crate) failed: bool,
    /// The name the open note was last exported under.
    pub(crate) exported: Option<String>,
    /// When the open note was last typed into, if that is not written yet.
    pub(crate) unsaved: Option<Instant>,
}

/// What can be chosen on the screen.
#[derive(Clone, Copy)]
pub(crate) enum Message {
    New,
    Open(usize),
    Back,
    Export,
    Delete,
    Typed(Typed),
}

impl Notes {
    /// The note being written.
    pub(crate) fn open(&self) -> Option<usize> {
        match *self.places.current() {
            Place::List => None,
            Place::Note(at) => Some(at),
        }
    }

    /// Goes from the list to a note.
    pub(crate) fn show(&mut self, at: usize) {
        self.places.home();
        self.places.push(Place::Note(at));
    }

    pub(crate) fn load(storage: &Storage) -> Self {
        let mut notes: Vec<Note> = storage
            .names()
            .unwrap_or_default()
            .iter()
            .filter_map(|name| {
                let number = name.parse().ok()?;
                let text = String::from_utf8(storage.read(name).ok()??).ok()?;
                Some(Note { number, text })
            })
            .collect();
        notes.sort_by_key(|note| std::cmp::Reverse(note.number));
        Self {
            notes,
            ..Self::default()
        }
    }

    /// Leaves the note being written. One with nothing in it is not kept.
    pub(crate) fn close(&mut self, storage: &Storage) {
        self.save(storage);
        self.exported = None;
        let open = self.open();
        self.places.home();
        if let Some(at) = open
            && self.notes[at].text.trim().is_empty()
        {
            self.delete(at, storage);
        }
    }

    pub(crate) fn delete(&mut self, at: usize, storage: &Storage) {
        // What was waiting to be written goes with it.
        self.unsaved = None;
        let note = self.notes.remove(at);
        self.failed = storage.remove(&note.number.to_string()).is_err();
        self.places.home();
        self.exported = None;
    }

    /// Copies a note to the shared folder.
    pub(crate) fn export(&mut self, at: usize, device: &mut Device) {
        let Some(shared) = device.shared() else {
            return;
        };
        let note = &self.notes[at];
        let name = shared.unused(&format!("Note {}", note.number), "txt");
        self.failed = shared.write(&name, note.text.as_bytes()).is_err();
        if !self.failed {
            println!("[NOTES] exported {name}");
            self.exported = Some(name);
        }
    }

    /// Takes a copy of a file Files was asked to open here, as a new note.
    pub(crate) fn import(&mut self, path: &std::path::Path, storage: &Storage) {
        // No more than a note holds, however long the file is.
        let mut start = Vec::new();
        let Ok(file) = std::fs::File::open(path) else {
            return;
        };
        let most = LONGEST as u64 * 4;
        if std::io::Read::read_to_end(&mut std::io::Read::take(file, most), &mut start).is_err() {
            return;
        }
        self.take_in(&String::from_utf8_lossy(&start), storage);
        println!("[NOTES] imported");
    }

    /// Makes a new note of text from elsewhere, and opens it.
    pub(crate) fn take_in(&mut self, text: &str, storage: &Storage) {
        self.close(storage);
        self.create();
        let note = &mut self.notes[0];
        note.text = text.chars().take(LONGEST).collect();
        let name = note.number.to_string();
        self.failed = storage.write(&name, note.text.as_bytes()).is_err();
    }

    pub(crate) fn create(&mut self) {
        let number = self.notes.iter().map(|n| n.number).max().unwrap_or(0) + 1;
        let text = String::new();
        self.notes.insert(0, Note { number, text });
        self.show(0);
    }

    pub(crate) fn write(&mut self, typed: Typed) {
        let Some(note) = self.open().and_then(|at| self.notes.get_mut(at)) else {
            return;
        };
        match typed {
            Typed::Delete => {
                note.text.pop();
            }
            Typed::Copy | Typed::Paste => return,
            _ if note.text.chars().count() >= LONGEST => return,
            Typed::Char(c) => note.text.push(c),
            Typed::Enter => note.text.push('\n'),
        }
        self.unsaved = Some(Instant::now());
    }

    /// Writes the open note, if it has changed since it was last written.
    pub(crate) fn save(&mut self, storage: &Storage) {
        if self.unsaved.take().is_none() {
            return;
        }
        if let Some(note) = self.open().and_then(|at| self.notes.get(at)) {
            let name = note.number.to_string();
            self.failed = storage.write(&name, note.text.as_bytes()).is_err();
        }
    }
}
