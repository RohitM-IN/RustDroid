//! The drawings kept, each a file named by a number.

use crate::sketch::{Drawing, Stroke, decode, encode, on_its_own, paper};
use rd_sdk::{Device, Picture, Storage};

/// The drawings kept, and the one being worked on.
pub struct Book {
    pub drawing: Drawing,
    number: u32,
    storage: Storage,
}

impl Book {
    /// The newest drawing, as it was left.
    pub fn open() -> Self {
        let mut book = Self {
            drawing: Drawing::default(),
            number: 1,
            storage: Device.storage(),
        };
        if let Some(&newest) = book.numbers().first() {
            book.take(newest);
        }
        book
    }

    /// The newest first.
    pub fn numbers(&self) -> Vec<u32> {
        let names = self.storage.names().unwrap_or_default();
        let mut numbers: Vec<u32> = names.iter().filter_map(|n| n.parse().ok()).collect();
        numbers.sort_unstable_by(|a, b| b.cmp(a));
        numbers
    }

    pub fn read(&self, number: u32) -> Vec<Stroke> {
        let found = self.storage.read(&number.to_string());
        decode(&found.ok().flatten().unwrap_or_default())
    }

    pub fn take(&mut self, number: u32) {
        self.number = number;
        let strokes = self.read(number);
        self.drawing.show(strokes);
    }

    pub fn another(&mut self) {
        self.number = self.numbers().first().map_or(1, |n| n + 1);
        self.drawing.show(Vec::new());
    }

    /// Copies the drawing to the shared folder, as a picture.
    pub fn export(&self) {
        let Some(shared) = Device.shared() else {
            return;
        };
        let picture = Picture::of(&on_its_own(&self.drawing.strokes), paper());
        let name = shared.unused(&format!("Drawing {}", self.number), "bmp");
        match shared.write(&name, &picture.encode()) {
            Ok(()) => println!("[SKETCH] exported {name}"),
            Err(error) => println!("[SKETCH] cannot export: {error}"),
        }
    }

    /// Keeps the drawing as it is now. An empty one is not kept.
    pub fn save(&self) {
        let name = self.number.to_string();
        let saved = if self.drawing.strokes.is_empty() {
            self.storage.remove(&name)
        } else {
            self.storage.write(&name, &encode(&self.drawing.strokes))
        };
        if let Err(error) = saved {
            println!("[SKETCH] cannot save: {error}");
        }
    }
}
