//! Notes: write them, and they are kept. Each is one file of text, named by a number.

use rd_sdk::{App, Device, Font, HEIGHT, KEYBOARD, Rect, Screen, Storage, Typed, WIDTH};

const NEW: Rect = Rect::new(496, 56, 188, 80);
const BACK: Rect = Rect::new(36, 56, 160, 80);
const DELETE: Rect = Rect::new(524, 56, 160, 80);
/// Where the list and the text of a note begin, and how tall each is per entry.
const TOP: u32 = 180;
const ROW: u32 = 128;
const LINE: u32 = 48;
const SIZE: f32 = 32.0;
const LONGEST: usize = 4000;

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
}

/// The lines `text` takes in `width`, broken between words where there are any.
fn wrap(text: &str, width: u32, measure: impl Fn(&str) -> u32) -> Vec<String> {
    let mut lines = Vec::new();
    for written in text.split('\n') {
        let mut line = String::new();
        for c in written.chars() {
            line.push(c);
            if measure(&line) > width && line.chars().count() > 1 {
                // Back to the last space, or else just before this character.
                let at = match line.rfind(' ') {
                    Some(space) if space > 0 && c != ' ' => space + 1,
                    _ => line.len() - c.len_utf8(),
                };
                let rest = line.split_off(at);
                lines.push(std::mem::replace(&mut line, rest));
            }
        }
        lines.push(line);
    }
    lines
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
        if let Some(at) = self.open.take()
            && self.notes[at].text.trim().is_empty()
        {
            self.delete(at, storage);
        }
    }

    fn delete(&mut self, at: usize, storage: &Storage) {
        let note = self.notes.remove(at);
        self.failed = storage.remove(&note.number.to_string()).is_err();
        self.open = None;
    }

    fn create(&mut self) {
        let number = self.notes.iter().map(|n| n.number).max().unwrap_or(0) + 1;
        let text = String::new();
        self.notes.insert(0, Note { number, text });
        self.open = Some(0);
    }

    fn write(&mut self, typed: Typed, storage: &Storage) {
        let Some(note) = self.open.and_then(|at| self.notes.get_mut(at)) else {
            return;
        };
        match typed {
            Typed::Delete => {
                note.text.pop();
            }
            _ if note.text.chars().count() >= LONGEST => return,
            Typed::Char(c) => note.text.push(c),
            Typed::Enter => note.text.push('\n'),
        }
        let name = note.number.to_string();
        self.failed = storage.write(&name, note.text.as_bytes()).is_err();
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

    fn draw(&self, screen: &mut Screen) {
        let theme = screen.theme;
        let font = &screen.fonts.regular;
        if let Some(note) = self.open.and_then(|at| self.notes.get(at)) {
            screen.button(BACK, "Back");
            screen.button(DELETE, "Delete");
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
        if self.failed {
            screen.centred("Could not save", TOP - 36, 26.0);
        }
    }

    fn tap(&mut self, x: i32, y: i32, device: &mut Device) {
        let storage = device.storage();
        if let Some(at) = self.open {
            if BACK.contains(x, y) {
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

    fn back(&mut self) {
        if self.open.is_some() {
            self.close(&Device.storage());
            println!("[NOTES] closed: {}", self.notes.len());
        }
    }

    fn drag(&mut self, dy: i32) {
        if self.open.is_none() {
            let to = i64::from(self.scroll) - i64::from(dy);
            self.scroll = to.clamp(0, i64::from(self.most())) as u32;
        }
    }

    fn keyboard(&self) -> bool {
        self.open.is_some()
    }

    fn typed(&mut self, typed: Typed, device: &mut Device) {
        self.write(typed, &device.storage());
        println!("[NOTES] typed");
    }
}

fn main() {
    rd_sdk::run(Notes::default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_break_between_words_or_else_anywhere() {
        let count = |line: &str| line.chars().count() as u32;
        assert_eq!(wrap("one two three", 8, count), ["one two ", "three"]);
        assert_eq!(
            wrap("abcdefgh\n\ni", 3, count),
            ["abc", "def", "gh", "", "i"]
        );
        assert_eq!(wrap("", 3, count), [""]);
    }
}
