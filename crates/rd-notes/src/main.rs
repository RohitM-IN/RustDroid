//! Notes: write them, and they are kept. Each is one file of text, named by a number.

mod notes;

use notes::{Message, Notes, PAUSE};
use rd_sdk::design::{App, Page, item};
use rd_sdk::{Chosen, Device};
use std::time::Duration;

impl App for Notes {
    type Msg = Message;

    fn page(&self) -> Page<Message> {
        let word = match &self.exported {
            _ if self.failed => "Could not save".into(),
            Some(name) if self.open().is_some() => format!("Saved as {name}"),
            _ => String::new(),
        };
        if let Some(note) = self.open().and_then(|at| self.notes.get(at)) {
            return Page::new("Note")
                .back(Message::Back)
                .action("Save to", Message::Export)
                .danger("Delete", Message::Delete)
                .note(word)
                .text_area(&note.text, Message::Changed);
        }
        let page = Page::new("Notes")
            .action("Open", Message::Pick)
            .floating("New", Message::New)
            .note(word);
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
            (Message::Pick, _) => {
                device.pick(&["txt", "md"]);
            }
            (Message::Export, Some(at)) => self.export(at, device),
            (Message::Delete, Some(at)) => {
                self.delete(at, &storage);
                println!("[NOTES] deleted: {}", self.notes.len());
            }
            (Message::Export | Message::Delete, None) => {}
            (Message::Changed(text), _) => {
                self.write(text);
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
        match device.chosen() {
            Some(Chosen::Opened { path, .. }) => self.import(&path, &device.storage()),
            Some(Chosen::Saved(name)) => {
                println!("[NOTES] saved {name}");
                self.exported = Some(name);
            }
            Some(Chosen::Failed) => self.failed = true,
            Some(Chosen::Cancelled) | None => {}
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
