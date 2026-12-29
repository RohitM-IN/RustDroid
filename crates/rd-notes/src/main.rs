//! Notes: write them, and they are kept. Each is one file of text, named by a number.

use rd_sdk::design::{App, Page, item};
use rd_sdk::nav::Stack;
use rd_sdk::{Device, Storage, Typed};
use std::time::{Duration, Instant};

const LONGEST: usize = 4000;
/// How long after a key the note is written: typing is not to wait on storage.
const PAUSE: Duration = Duration::from_millis(800);

#[derive(Clone, PartialEq)]
struct Note {
    number: u32,
    text: String,
}

#[derive(Clone, Copy, PartialEq, Default)]
enum Place {
    #[default]
    List,
    /// By its place in the list.
    Note(usize),
}

#[derive(Clone, PartialEq, Default)]
struct Notes {
    /// The newest first.
    notes: Vec<Note>,
    /// The list, and over it the note being written.
    places: Stack<Place>,
    /// The last thing that could not be saved.
    failed: bool,
    /// The name the open note was last exported under.
    exported: Option<String>,
    /// When the open note was last typed into, if that is not written yet.
    unsaved: Option<Instant>,
}

/// What can be chosen on the screen.
#[derive(Clone, Copy)]
enum Message {
    New,
    Open(usize),
    Back,
    Export,
    Delete,
    Typed(Typed),
}

impl Notes {
    /// The note being written.
    fn open(&self) -> Option<usize> {
        match *self.places.current() {
            Place::List => None,
            Place::Note(at) => Some(at),
        }
    }

    /// Goes from the list to a note.
    fn show(&mut self, at: usize) {
        self.places.home();
        self.places.push(Place::Note(at));
    }

    fn load(storage: &Storage) -> Self {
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
    fn close(&mut self, storage: &Storage) {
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

    fn delete(&mut self, at: usize, storage: &Storage) {
        // What was waiting to be written goes with it.
        self.unsaved = None;
        let note = self.notes.remove(at);
        self.failed = storage.remove(&note.number.to_string()).is_err();
        self.places.home();
        self.exported = None;
    }

    /// Copies a note to the shared folder.
    fn export(&mut self, at: usize, device: &mut Device) {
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
    fn import(&mut self, path: &std::path::Path, storage: &Storage) {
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
    fn take_in(&mut self, text: &str, storage: &Storage) {
        self.close(storage);
        self.create();
        let note = &mut self.notes[0];
        note.text = text.chars().take(LONGEST).collect();
        let name = note.number.to_string();
        self.failed = storage.write(&name, note.text.as_bytes()).is_err();
    }

    fn create(&mut self) {
        let number = self.notes.iter().map(|n| n.number).max().unwrap_or(0) + 1;
        let text = String::new();
        self.notes.insert(0, Note { number, text });
        self.show(0);
    }

    fn write(&mut self, typed: Typed) {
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
    fn save(&mut self, storage: &Storage) {
        if self.unsaved.take().is_none() {
            return;
        }
        if let Some(note) = self.open().and_then(|at| self.notes.get(at)) {
            let name = note.number.to_string();
            self.failed = storage.write(&name, note.text.as_bytes()).is_err();
        }
    }
}

impl App for Notes {
    type Msg = Message;

    fn page(&self) -> Page<Message> {
        let word = match &self.exported {
            _ if self.failed => "Could not save".into(),
            Some(name) if self.open().is_some() => format!("Exported as {name}"),
            _ => String::new(),
        };
        if let Some(note) = self.open().and_then(|at| self.notes.get(at)) {
            return Page::new("Note")
                .back(Message::Back)
                .action("Export", Message::Export)
                .danger("Delete", Message::Delete)
                .note(word)
                .editor(&note.text, Message::Typed);
        }
        let page = Page::new("Notes").action("New", Message::New).note(word);
        if self.notes.is_empty() {
            return page.empty("No notes yet", "Choose New to write one");
        }
        page.items(self.notes.iter().enumerate().map(|(at, note)| {
            let first = note.text.lines().find(|l| !l.trim().is_empty());
            item(first.unwrap_or("Empty note")).tap(Message::Open(at))
        }))
    }

    fn update(&mut self, message: Message, device: &mut Device) {
        let storage = device.storage();
        match (message, self.open()) {
            (Message::New, _) => {
                self.create();
                println!("[NOTES] new");
            }
            (Message::Open(at), _) => {
                self.show(at);
                println!("[NOTES] opened");
            }
            (Message::Back, _) => {
                self.close(&storage);
                println!("[NOTES] closed: {}", self.notes.len());
            }
            (Message::Export, Some(at)) => self.export(at, device),
            (Message::Delete, Some(at)) => {
                self.delete(at, &storage);
                println!("[NOTES] deleted: {}", self.notes.len());
            }
            (Message::Export | Message::Delete, None) => {}
            (Message::Typed(typed), _) => {
                self.write(typed);
                println!("[NOTES] typed");
            }
        }
    }

    fn start(&mut self, device: &mut Device) {
        *self = Self::load(&device.storage());
        println!("[NOTES] loaded: {}", self.notes.len());
    }

    /// The number of the open note. Its text is stored already.
    fn save(&self) -> Option<Vec<u8>> {
        let open = self.open().and_then(|at| self.notes.get(at));
        let number = open.map_or(0, |note| note.number);
        Some(number.to_string().into_bytes())
    }

    fn restore(&mut self, saved: &[u8]) {
        let number = String::from_utf8_lossy(saved).parse().ok();
        let found = self.notes.iter().position(|n| Some(n.number) == number);
        if let Some(at) = found {
            self.show(at);
        }
    }

    fn tick(&mut self, device: &mut Device) {
        if let Some(path) = device.opened() {
            self.import(&path, &device.storage());
        }
        if let Some(text) = device.received_text() {
            self.take_in(&text, &device.storage());
            println!("[NOTES] received");
        }
        if self.unsaved.is_some_and(|since| since.elapsed() >= PAUSE) {
            self.save(&device.storage());
        }
    }

    fn every(&self) -> Option<Duration> {
        self.unsaved.map(|_| PAUSE)
    }

    fn visibility(&mut self, visible: bool, device: &mut Device) {
        if !visible {
            self.save(&device.storage());
        }
    }
}

fn main() {
    rd_sdk::design::run(Notes::default())
}
