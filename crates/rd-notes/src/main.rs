//! Notes: write them, and they are kept. Each is one file of text, named by a number.

use rd_sdk::{App, Device, Font, HEIGHT, KEYBOARD, Rect, Screen, Storage, Typed, WIDTH, wrap};
use std::time::{Duration, Instant};

const NEW: Rect = Rect::new(496, 56, 188, 80);
const BACK: Rect = Rect::new(36, 56, 160, 80);
const EXPORT: Rect = Rect::new(280, 56, 160, 80);
const DELETE: Rect = Rect::new(524, 56, 160, 80);
/// Where the list and the text of a note begin, and how tall each is per entry.
const TOP: u32 = 180;
const ROW: u32 = 128;
const LINE: u32 = 48;
const SIZE: f32 = 32.0;
const LONGEST: usize = 4000;
/// How long after a key the note is written: typing is not to wait on storage.
const PAUSE: Duration = Duration::from_millis(800);

#[derive(Clone, PartialEq)]
struct Note {
    number: u32,
    text: String,
}

#[derive(Clone, PartialEq, Default)]
struct Notes {
    /// The newest first.
    notes: Vec<Note>,
    /// The note being written.
    open: Option<usize>,
    /// How far down the list is scrolled.
    scroll: u32,
    /// The last thing that could not be saved.
    failed: bool,
    /// The name the open note was last exported under.
    exported: Option<String>,
    /// When the open note was last typed into, if that is not written yet.
    unsaved: Option<Instant>,
}

/// `text`, cut short with an ellipsis to fit `width`.
fn short(font: &Font, text: &str, width: u32) -> String {
    if font.width(text, SIZE) <= width {
        return text.into();
    }
    let mut cut = text.to_owned();
    while cut.pop().is_some() && font.width(&format!("{cut}…"), SIZE) > width {}
    format!("{cut}…")
}

impl Notes {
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
        if let Some(at) = self.open.take()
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
        self.open = None;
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
        let text = String::from_utf8_lossy(&start);
        self.close(storage);
        self.create();
        let note = &mut self.notes[0];
        note.text = text.chars().take(LONGEST).collect();
        let name = note.number.to_string();
        self.failed = storage.write(&name, note.text.as_bytes()).is_err();
        println!("[NOTES] imported");
    }

    fn create(&mut self) {
        let number = self.notes.iter().map(|n| n.number).max().unwrap_or(0) + 1;
        let text = String::new();
        self.notes.insert(0, Note { number, text });
        self.open = Some(0);
    }

    fn write(&mut self, typed: Typed) {
        let Some(note) = self.open.and_then(|at| self.notes.get_mut(at)) else {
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
        if let Some(note) = self.open.and_then(|at| self.notes.get(at)) {
            let name = note.number.to_string();
            self.failed = storage.write(&name, note.text.as_bytes()).is_err();
        }
    }

    /// The furthest the list scrolls.
    fn most(&self) -> u32 {
        (self.notes.len() as u32 * ROW).saturating_sub(HEIGHT - TOP)
    }

    fn row(&self, at: usize) -> Option<Rect> {
        let y = (TOP + at as u32 * ROW).checked_sub(self.scroll)?;
        // Those scrolled under the title, or off the bottom, are not there.
        (TOP..HEIGHT)
            .contains(&y)
            .then(|| Rect::new(36, y, WIDTH - 72, ROW - 16))
    }
}

impl App for Notes {
    fn start(&mut self, device: &mut Device) {
        *self = Self::load(&device.storage());
        println!("[NOTES] loaded: {}", self.notes.len());
    }

    /// How far the list is scrolled, and the number of the open note. The text is stored
    /// already.
    fn save(&self) -> Option<Vec<u8>> {
        let open = self.open.and_then(|at| self.notes.get(at));
        let number = open.map_or(0, |note| note.number);
        Some(format!("{} {number}", self.scroll).into_bytes())
    }

    fn restore(&mut self, saved: &[u8]) {
        let saved = String::from_utf8_lossy(saved);
        let Some((scroll, number)) = saved.split_once(' ') else {
            return;
        };
        self.scroll = scroll.parse().unwrap_or(0).min(self.most());
        let number = number.parse().ok();
        self.open = self.notes.iter().position(|n| Some(n.number) == number);
    }

    fn draw(&self, screen: &mut Screen) {
        let theme = screen.theme;
        let font = &screen.fonts.regular;
        if let Some(note) = self.open.and_then(|at| self.notes.get(at)) {
            screen.button(BACK, "Back");
            screen.button(DELETE, "Delete");
            screen.button(EXPORT, "Export");
            let area = Rect::new(36, TOP, WIDTH - 72, KEYBOARD - TOP - 24);
            screen.card(area);
            let lines = wrap(&note.text, area.width - 64, |line| font.width(line, SIZE));
            // The end, where the typing is.
            let room = ((area.height - 48) / LINE) as usize;
            let shown = &lines[lines.len().saturating_sub(room)..];
            for (y, line) in (area.y + 24..).step_by(LINE as usize).zip(shown) {
                screen.canvas.text(font, line, 68, y, SIZE, theme.text);
            }
            let last = shown.last().map_or("", String::as_str);
            let y = area.y + 24 + (shown.len() as u32).saturating_sub(1) * LINE;
            let x = 68 + font.width(last, SIZE) + 2;
            screen.canvas.fill(Rect::new(x, y, 3, 40), theme.accent);
        } else {
            screen.title("Notes");
            screen.button(NEW, "New note");
            if self.notes.is_empty() {
                screen.centred("No notes yet", 600, 36.0);
            }
            for (at, note) in self.notes.iter().enumerate() {
                let Some(area) = self.row(at) else {
                    continue;
                };
                screen.card(area);
                let first = note.text.lines().find(|l| !l.trim().is_empty());
                let title = short(font, first.unwrap_or("Empty note"), area.width - 64);
                let y = area.y + 36;
                screen.canvas.text(font, &title, 68, y, SIZE, theme.text);
            }
        }
        if let Some(name) = self.exported.as_ref().filter(|_| self.open.is_some()) {
            screen.centred(&format!("Exported as {name}"), TOP - 36, 26.0);
        }
        if self.failed {
            screen.centred("Could not save", TOP - 36, 26.0);
        }
    }

    fn tap(&mut self, x: i32, y: i32, device: &mut Device) {
        let storage = device.storage();
        if let Some(at) = self.open {
            if EXPORT.contains(x, y) {
                self.export(at, device);
            } else if BACK.contains(x, y) {
                self.close(&storage);
                println!("[NOTES] closed: {}", self.notes.len());
            } else if DELETE.contains(x, y) {
                self.delete(at, &storage);
                println!("[NOTES] deleted: {}", self.notes.len());
            }
        } else if NEW.contains(x, y) {
            self.create();
            println!("[NOTES] new");
        } else if let Some(at) =
            (0..self.notes.len()).find(|&at| self.row(at).is_some_and(|a| a.contains(x, y)))
        {
            self.open = Some(at);
            println!("[NOTES] opened");
        }
    }

    fn back(&mut self) -> bool {
        let open = self.open.is_some();
        if open {
            self.close(&Device.storage());
            println!("[NOTES] closed: {}", self.notes.len());
        }
        open
    }

    fn drag(&mut self, dy: i32) {
        if self.open.is_none() {
            let to = i64::from(self.scroll) - i64::from(dy);
            self.scroll = to.clamp(0, i64::from(self.most())) as u32;
        }
    }

    fn update(&mut self, device: &mut Device) {
        if let Some(path) = device.opened() {
            self.import(&path, &device.storage());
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

    fn keyboard(&self) -> bool {
        self.open.is_some()
    }

    fn copy(&self) -> Option<String> {
        let note = self.open.and_then(|at| self.notes.get(at));
        note.map(|note| note.text.clone())
    }

    fn multiline(&self) -> bool {
        true
    }

    fn typed(&mut self, typed: Typed, _device: &mut Device) {
        self.write(typed);
        println!("[NOTES] typed");
    }
}

fn main() {
    rd_sdk::run(Notes::default())
}
