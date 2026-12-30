//! What is open: a picture, a text being edited, an archive or a file with no preview.

use crate::browse::picture;
use crate::disk::Item;
use crate::doc::{Doc, Line};
use crate::jobs::Job;
use rd_sdk::Typed;
use rd_sdk::design::Image;
use std::cell::RefCell;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;

#[derive(Clone, PartialEq)]
pub enum Opened {
    Picture(Viewer),
    Text(Editor),
    /// An archive and the names in it.
    Archive(PathBuf, Rc<Vec<String>>),
    Other(Item),
}

impl Opened {
    pub fn archive(path: &Path) -> Self {
        let names = fs::File::open(path)
            .ok()
            .and_then(|file| zip::ZipArchive::new(file).ok())
            .map(|zip| {
                let names = zip.file_names().take(200).filter_map(Result::ok);
                names.map(|name| name.into_owned()).collect()
            });
        let mut names: Vec<String> = names.unwrap_or_default();
        names.sort();
        Self::Archive(path.to_owned(), Rc::new(names))
    }
}

/// The zoom at which a picture just fits, and the most it can be.
const FITTED: u32 = 100;
const CLOSEST: u32 = 800;
/// The middle of where the picture is drawn, near enough that of the screen.
fn middle() -> (i32, i32) {
    let area = rd_sdk::area();
    (area.width as i32 / 2, area.height as i32 / 2)
}

/// The pictures of a list, one at a time.
#[derive(Clone, PartialEq)]
pub struct Viewer {
    pictures: Rc<Vec<PathBuf>>,
    pub at: usize,
    pub picture: Option<Image>,
    /// Percent of the size that fits.
    pub zoom: u32,
    /// How far the picture is moved from the middle.
    pub moved: (i32, i32),
}

impl Viewer {
    pub fn new(pictures: Vec<PathBuf>, first: &Path) -> Self {
        let at = pictures.iter().position(|p| p == first).unwrap_or(0);
        let mut viewer = Self {
            pictures: Rc::new(pictures),
            at,
            picture: None,
            zoom: FITTED,
            moved: (0, 0),
        };
        viewer.load();
        viewer
    }

    pub fn path(&self) -> PathBuf {
        self.pictures.get(self.at).cloned().unwrap_or_default()
    }

    pub fn count(&self) -> usize {
        self.pictures.len()
    }

    fn load(&mut self) {
        let item = Item::at(self.path());
        self.picture = item.as_ref().and_then(picture).map(Image::new);
        self.zoom = FITTED;
        self.moved = (0, 0);
    }

    /// Moves to the next picture, or the one before, unless zoomed in, when a swipe pans.
    pub fn swiped(&mut self, by: isize) {
        let to = self.at.checked_add_signed(by);
        if let Some(to) = to.filter(|&to| to < self.pictures.len() && self.zoom == FITTED) {
            self.at = to;
            self.load();
        }
    }

    pub fn zoom_by(&mut self, closer: bool) {
        let to = if closer { self.zoom * 2 } else { self.zoom / 2 };
        self.zoom_to(to, middle());
    }

    /// Two fingers around `at` moved apart or together.
    pub fn pinch(&mut self, scale: f32, at: (i32, i32)) {
        self.zoom_to((self.zoom as f32 * scale).round() as u32, at);
    }

    /// Zooms so that what is at `at` stays there.
    fn zoom_to(&mut self, zoom: u32, at: (i32, i32)) {
        let zoom = zoom.clamp(FITTED, CLOSEST);
        let grown = f64::from(zoom) / f64::from(self.zoom);
        let follow = |moved: i32, at: i32, middle: i32| {
            let from = f64::from(at - middle);
            (from + (f64::from(moved) - from) * grown).round() as i32
        };
        self.moved = (
            follow(self.moved.0, at.0, middle().0),
            follow(self.moved.1, at.1, middle().1),
        );
        self.zoom = zoom;
        if zoom == FITTED {
            self.moved = (0, 0);
        }
        self.pan(0, 0);
    }

    pub fn pan(&mut self, dx: i32, dy: i32) {
        if self.zoom > FITTED {
            let most = rd_sdk::sized(360) as i32 * self.zoom as i32 / FITTED as i32;
            self.moved.0 = (self.moved.0 + dx).clamp(-most, most);
            self.moved.1 = (self.moved.1 + dy).clamp(-most, most);
        }
    }
}

/// Which part of the text is on the screen.
#[derive(Default)]
pub struct Window {
    /// Where the first line shown begins.
    pub top: u64,
    /// How many pixels of it have scrolled out of sight, or are still to be scrolled.
    pub down: i32,
    /// The lines last drawn, needed to make sense of a tap.
    pub lines: Vec<Line>,
    /// Where the cursor was, so that it is followed only when it moves.
    pub followed: Option<u64>,
}

#[derive(Clone)]
pub struct Editor {
    pub path: PathBuf,
    pub doc: Rc<RefCell<Doc>>,
    pub cursor: u64,
    pub writable: bool,
    pub unsaved: bool,
    /// Counts changes to what is shown, so that the screen is drawn again.
    changed: u64,
    pub window: Rc<RefCell<Window>>,
}

impl PartialEq for Editor {
    fn eq(&self, other: &Self) -> bool {
        (&self.path, self.cursor, self.unsaved, self.changed)
            == (&other.path, other.cursor, other.unsaved, other.changed)
    }
}

/// Whether the beginning of a file reads as text.
fn text_like(start: &[u8]) -> bool {
    !start.contains(&0)
        && match std::str::from_utf8(start) {
            Ok(_) => true,
            // Cut through the last character.
            Err(error) => error.error_len().is_none(),
        }
}

impl Editor {
    /// `None` if it is not text. Only its beginning is read, however large it is.
    pub fn load(path: &Path, writable: bool) -> Option<Self> {
        let doc = Doc::open(path).ok()?;
        if !text_like(&doc.read(0, 4096)) {
            return None;
        }
        Some(Self {
            path: path.to_owned(),
            doc: Rc::new(RefCell::new(doc)),
            cursor: 0,
            writable,
            unsaved: false,
            changed: 0,
            window: Rc::default(),
        })
    }

    /// The writing of what is now shown over the file, a part at a time.
    pub fn save(&self) -> io::Result<Job> {
        Job::save(Rc::clone(&self.doc), &self.path)
    }

    /// Reads the file afresh once it has been saved.
    pub fn saved(&mut self) {
        if let Ok(doc) = Doc::open(&self.path) {
            *self.doc.borrow_mut() = doc;
        }
        self.unsaved = false;
        self.changed += 1;
    }

    pub fn typed(&mut self, typed: Typed) {
        if !self.writable {
            return;
        }
        let mut doc = self.doc.borrow_mut();
        let at = self.cursor;
        let mut buffer = [0; 4];
        let added: &[u8] = match typed {
            Typed::Delete => {
                if at == 0 {
                    return;
                }
                let mut from = doc.before(at);
                // A line break of two characters goes as one.
                if from > 0 && doc.read(from - 1, at) == b"\r\n" {
                    from -= 1;
                }
                doc.remove(from, at);
                self.cursor = from;
                &[]
            }
            Typed::Char(c) => c.encode_utf8(&mut buffer).as_bytes(),
            Typed::Enter => b"\n",
            Typed::Copy | Typed::Paste | Typed::Cut => return,
        };
        doc.insert(self.cursor, added);
        self.cursor += added.len() as u64;
        // What was taken from before the first line moves where that begins.
        let mut window = self.window.borrow_mut();
        window.top = window.top.min(self.cursor);
        self.unsaved = true;
        self.changed += 1;
    }

    /// Puts the cursor where the text was tapped, measured from its top left corner.
    pub fn place_cursor(&mut self, x: i32, y: i32) {
        let window = self.window.borrow();
        let down = (y + window.down).max(0) as u32;
        let line = window
            .lines
            .get((down / crate::view::line_height()) as usize);
        self.cursor = match line.or(window.lines.last()) {
            Some(line) => line
                .ends
                .iter()
                .find(|&&(_, end)| i64::from(end) > i64::from(x))
                .map_or(line.end, |&(at, _)| at),
            None => 0,
        };
    }

    /// Scrolls `by` pixels further into the text. The drawing works out which lines that is.
    pub fn scroll_by(&mut self, by: i32) {
        self.window.borrow_mut().down += by;
        self.changed += 1;
    }

    /// Goes to the line `part` of the way through, out of `whole`.
    pub fn jump(&mut self, part: u32, whole: u32) {
        let len = self.doc.borrow().len();
        let mut window = self.window.borrow_mut();
        window.top = len / u64::from(whole.max(1)) * u64::from(part.min(whole));
        window.down = 0;
        self.changed += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_edited_at_the_cursor_and_saved() {
        let roots = crate::disk::tests::roots("edit");
        let path = roots.shared.join("n.txt");
        fs::write(&path, "ac").unwrap();
        let mut editor = Editor::load(&path, true).unwrap();
        editor.cursor = 1;
        editor.typed(Typed::Char('é'));
        editor.typed(Typed::Char('b'));
        assert_eq!(editor.doc.borrow().read(0, 100), "aébc".as_bytes());
        editor.typed(Typed::Delete);
        editor.typed(Typed::Delete);
        editor.typed(Typed::Enter);
        assert!(editor.unsaved);
        let mut job = editor.save().unwrap();
        while !job.work(std::time::Duration::from_secs(1)).unwrap() {}
        editor.saved();
        assert_eq!(fs::read_to_string(path).unwrap(), "a\nc");
        assert_eq!(editor.doc.borrow().read(0, 100), b"a\nc");
    }
}
