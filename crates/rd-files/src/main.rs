//! Files: the shared folder and the SD card, to browse and manage, and the system's own files,
//! to read and copy from.

mod actions;
mod browse;
mod disk;
mod doc;
mod jobs;
mod open;
mod touch;
mod view;

use disk::{Item, Root, Roots};
use jobs::Job;
use open::{Editor, Opened, Viewer};
use rd_sdk::{
    App, Canvas, Device, HEIGHT, KEYBOARD, Permission, Picture, Rect, Screen, Storage, Typed,
};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// Anything larger is listed but not decoded.
const LARGEST: u64 = 8 << 20;
const FAVOURITES: &str = "favourites";
/// Between looks over every folder while the home screen is up.
const OVERVIEW: Duration = Duration::from_secs(10);

/// Something large, or that cannot be compared: equal only to itself.
#[derive(Debug)]
struct Same<T>(Rc<T>);

impl<T> Same<T> {
    fn new(value: T) -> Self {
        Self(Rc::new(value))
    }
}

impl<T> Clone for Same<T> {
    fn clone(&self) -> Self {
        Self(Rc::clone(&self.0))
    }
}

impl<T> PartialEq for Same<T> {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

#[derive(Clone, PartialEq, Default)]
enum At {
    #[default]
    Home,
    /// A folder: its place, and the way to it from there.
    Folder(Root, PathBuf),
    Category(Category),
    Favourites,
    Bin,
    Storage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Category {
    Pictures,
    Text,
    Archives,
    Recent,
}

impl Category {
    const ALL: [Self; 4] = [Self::Pictures, Self::Text, Self::Archives, Self::Recent];

    fn name(self) -> &'static str {
        match self {
            Self::Pictures => "Pictures",
            Self::Text => "Text",
            Self::Archives => "Archives",
            Self::Recent => "Recent",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Folder,
    Picture,
    Text,
    Archive,
    Other,
}

impl Kind {
    fn of(item: &Item) -> Self {
        if item.folder {
            return Self::Folder;
        }
        match item.extension().as_str() {
            "bmp" | "png" | "jpg" | "jpeg" => Self::Picture,
            "txt" | "md" | "toml" | "conf" | "sh" | "log" => Self::Text,
            "zip" => Self::Archive,
            _ => Self::Other,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Folder => "Folder",
            Self::Picture => "Picture",
            Self::Text => "Text",
            Self::Archive => "Archive",
            Self::Other => "File",
        }
    }
}

#[derive(Clone, PartialEq)]
enum Preview {
    None,
    Picture(Same<Picture>),
    Lines(Rc<Vec<String>>),
}

#[derive(Clone, Copy, PartialEq, Default)]
enum Sort {
    #[default]
    Name,
    Size,
    Date,
}

impl Sort {
    fn name(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Size => "size",
            Self::Date => "date",
        }
    }
}

/// What the home screen sums up.
#[derive(Clone, PartialEq, Default)]
struct Summary {
    places: Vec<(Root, usize)>,
    files: usize,
    /// Bytes of pictures, of text, of archives and of everything else.
    bytes: [u64; 4],
}

/// What the storage screen shows.
#[derive(Clone, PartialEq, Default)]
struct Usage {
    /// What takes the most: folders with all inside them, and files.
    biggest: Vec<(Item, u64)>,
    /// Bytes free on each volume, once allowed.
    free: Vec<(String, u64)>,
}

/// What was copied or cut, until it is pasted.
#[derive(Clone, PartialEq)]
struct Clipboard {
    paths: Vec<PathBuf>,
    moving: bool,
}

#[derive(Clone, PartialEq)]
enum Naming {
    Folder,
    File,
    Rename(PathBuf),
    Archive(Vec<PathBuf>),
}

#[derive(Clone, PartialEq)]
enum Sure {
    Delete(Vec<PathBuf>),
    EmptyBin,
}

#[derive(Clone, PartialEq)]
enum Dialog {
    Menu(Vec<&'static str>),
    Name(Naming, String),
    Confirm(Sure),
    Details(Vec<(&'static str, String)>),
    Unsaved,
}

#[derive(Clone, PartialEq, Default)]
struct Files {
    roots: Rc<Roots>,
    at: At,
    items: Rc<Vec<Item>>,
    previews: BTreeMap<PathBuf, (u64, Preview)>,
    summary: Summary,
    usage: Usage,
    open: Option<Opened>,
    scroll: u32,
    /// What is chosen, to act on together.
    selected: BTreeSet<PathBuf>,
    selecting: bool,
    clipboard: Option<Clipboard>,
    dialog: Option<Dialog>,
    /// What is searched for, while searching.
    query: Option<String>,
    typing: bool,
    sort: Sort,
    rows: bool,
    favourites: Vec<PathBuf>,
    /// Work under way, and how far it is.
    job: Option<Same<RefCell<Job>>>,
    progress: (u64, u64),
    /// Whether the text being saved is to be left once it is.
    leaving: bool,
    /// What the last action came to.
    note: String,
    /// When every folder was last looked over, which is only done without an index.
    overviewed: Option<Instant>,
    /// Everything shared, as the index service has it, and the version that is.
    index: Option<(u64, Same<Vec<Item>>)>,
    /// Whether the screen is behind the index.
    stale: bool,
}

fn size(bytes: u64) -> String {
    match bytes {
        0..1024 => format!("{bytes} bytes"),
        1024..0x10_0000 => format!("{} KB", bytes >> 10),
        0x10_0000..0x4000_0000 => format!("{:.1} MB", bytes as f64 / f64::from(1 << 20)),
        _ => format!("{:.1} GB", bytes as f64 / f64::from(1 << 30)),
    }
}

fn items(count: usize) -> String {
    match count {
        1 => "1 item".into(),
        _ => format!("{count} items"),
    }
}

/// The date `seconds` after 1970, as year, month and day.
fn date(seconds: u64) -> String {
    let (year, month, day) = rd_sdk::civil(seconds);
    format!("{year}-{month:02}-{day:02}")
}

impl App for Files {
    fn draw(&self, screen: &mut Screen<'_>) {
        view::draw(self, screen);
    }

    fn start(&mut self, device: &mut Device) {
        let kept = device.storage().read(FAVOURITES).ok().flatten();
        let kept = String::from_utf8(kept.unwrap_or_default()).unwrap_or_default();
        self.favourites = kept.lines().map(PathBuf::from).collect();
        self.consult(device);
        self.reload();
    }

    /// The folder that is open and how far down it: the place among `Root::ALL`, the scroll,
    /// then the way there.
    fn save(&self) -> Option<Vec<u8>> {
        let At::Folder(root, rest) = &self.at else {
            return None;
        };
        let place = Root::ALL.iter().position(|r| r == root)?;
        Some(format!("{place} {} {}", self.scroll, rest.to_str()?).into_bytes())
    }

    fn restore(&mut self, saved: &[u8]) {
        let saved = String::from_utf8_lossy(saved);
        let mut parts = saved.splitn(3, ' ');
        let place = parts.next().and_then(|p| p.parse::<usize>().ok());
        let scroll = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
        let (Some(&root), Some(rest)) = (place.and_then(|p| Root::ALL.get(p)), parts.next()) else {
            return;
        };
        // It may have gone meanwhile.
        if !self.roots.dir(root).join(rest).is_dir() {
            return;
        }
        self.go(At::Folder(root, PathBuf::from(rest)));
        self.scroll = scroll.min(self.most());
        self.load_previews();
    }

    fn tap(&mut self, x: i32, y: i32, device: &mut Device) {
        self.note.clear();
        if let Some(job) = &self.job {
            if view::CANCEL_JOB.contains(x, y) {
                job.0.borrow_mut().cancel();
                self.job = None;
                self.note = "Cancelled".into();
                self.reload();
            }
            return;
        }
        if self.dialog.is_some() {
            self.tap_dialog(x, y, device);
        } else if self.open.is_some() {
            self.tap_open(x, y);
        } else if self.at == At::Home {
            self.tap_home(x, y);
        } else {
            self.tap_list(x, y, device);
        }
        self.load_previews();
    }

    fn hold(&mut self, x: i32, y: i32, _device: &mut Device) -> bool {
        if self.open.is_some() || self.dialog.is_some() || self.job.is_some() {
            return false;
        }
        let Some(item) = self.entry_at(x, y) else {
            return false;
        };
        let path = self.items[item].path.clone();
        self.typing = false;
        self.selecting = true;
        self.selected.insert(path);
        println!("[FILES] selected: {}", self.selected.len());
        true
    }

    fn drag(&mut self, dy: i32) {
        if self.dialog.is_some() || self.job.is_some() {
            return;
        }
        match &mut self.open {
            Some(Opened::Picture(viewer)) => viewer.pan(0, dy),
            Some(Opened::Text(editor)) => editor.scroll_by(-dy),
            Some(_) => {}
            None => {
                let to = i64::from(self.scroll) - i64::from(dy);
                self.scroll = to.clamp(0, i64::from(self.most())) as u32;
            }
        }
    }

    fn drag_across(&mut self, dx: i32) {
        if let Some(Opened::Picture(viewer)) = &mut self.open {
            viewer.pan(dx, 0);
        }
    }

    fn pinches(&self) -> bool {
        self.dialog.is_none() && self.job.is_none() && matches!(self.open, Some(Opened::Picture(_)))
    }

    fn pinch(&mut self, scale: f32, x: i32, y: i32) {
        if let Some(Opened::Picture(viewer)) = &mut self.open {
            viewer.pinch(scale, (x, y));
        }
    }

    fn swiped(&mut self, dx: i32, dy: i32) {
        if let Some(Opened::Picture(viewer)) = &mut self.open
            && dx.abs() > 120
            && dx.abs() > dy.abs() * 2
        {
            viewer.swiped(if dx < 0 { 1 } else { -1 });
        }
    }

    fn visibility(&mut self, visible: bool, _device: &mut Device) {
        // What was added meanwhile is shown at once.
        if visible {
            self.overviewed = None;
        }
    }

    fn keyboard(&self) -> bool {
        self.typing
    }

    /// A name or search being typed. A whole file is not copied.
    fn copy(&self) -> Option<String> {
        match &self.dialog {
            Some(Dialog::Name(_, name)) => Some(name.clone()),
            Some(_) => None,
            None => self.query.clone(),
        }
    }

    fn multiline(&self) -> bool {
        self.dialog.is_none() && matches!(self.open, Some(Opened::Text(_)))
    }

    fn typed(&mut self, typed: Typed, _device: &mut Device) {
        let text = match &mut self.dialog {
            Some(Dialog::Name(_, name)) => name,
            Some(_) => return,
            None => {
                if let Some(Opened::Text(editor)) = &mut self.open {
                    editor.typed(typed);
                    return;
                }
                match &mut self.query {
                    Some(query) => query,
                    None => return,
                }
            }
        };
        match typed {
            Typed::Char(c) if text.chars().count() < 60 => text.push(c),
            Typed::Char(_) => {}
            Typed::Delete => {
                text.pop();
            }
            Typed::Enter if self.dialog.is_some() => self.confirm(),
            Typed::Enter => self.typing = false,
            // The framework's.
            Typed::Copy | Typed::Paste => {}
        }
        if self.dialog.is_none() && self.query.is_some() {
            self.scroll = 0;
            self.reload();
        }
    }

    /// Leaves whatever was last entered.
    fn back(&mut self) -> bool {
        if self.job.is_some() {
            return true;
        }
        self.note.clear();
        if self.dialog.take().is_some() {
            self.typing = false;
        } else if self.typing && matches!(self.open, Some(Opened::Text(_))) {
            // The keyboard goes first, leaving the text the whole screen.
            self.typing = false;
        } else if matches!(&self.open, Some(Opened::Text(editor)) if editor.unsaved) {
            self.dialog = Some(Dialog::Unsaved);
            self.typing = false;
        } else if self.open.take().is_some() {
            self.typing = false;
            self.reload();
        } else if self.selecting {
            self.selecting = false;
            self.selected.clear();
        } else if self.query.take().is_some() {
            self.typing = false;
            self.reload();
        } else {
            match self.at.clone() {
                At::Home => return false,
                At::Folder(root, rest) if rest.components().next().is_some() => {
                    let above = rest.parent().map(Path::to_owned).unwrap_or_default();
                    self.go(At::Folder(root, above));
                }
                _ => self.go(At::Home),
            }
        }
        println!("[FILES] back");
        true
    }

    fn every(&self) -> Option<Duration> {
        self.job.as_ref().map(|_| Duration::from_millis(1))
    }

    // Others add to the folders while this one is away.
    fn update(&mut self, device: &mut Device) {
        if self.job.is_some() {
            self.work();
            return;
        }
        self.consult(device);
        let still = self.open.is_none() && self.dialog.is_none() && self.query.is_none();
        // Without an index there is no knowing what changed, so the folders are read again: one
        // often, all of them seldom. The system's files never change.
        let unknown = self.index.is_none()
            && match self.at {
                At::Folder(root, _) => !root.read_only(),
                At::Home => self.overviewed.is_none_or(|at| at.elapsed() >= OVERVIEW),
                _ => false,
            };
        if still && (self.stale || unknown) {
            self.reload();
        }
        self.load_previews();
    }
}

fn main() {
    rd_sdk::run(Files::default())
}
