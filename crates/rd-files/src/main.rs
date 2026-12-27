//! Files: the shared folder and the SD card, to browse and manage, and the system's own files,
//! to read and copy from.

mod view;

use rd_sdk::{App, Canvas, Device, HEIGHT, KEYBOARD, Picture, Rect, Screen, Storage, Typed};
use std::collections::BTreeSet;

const BACK: Rect = Rect::new(36, 56, 96, 96);
/// The buttons at the top of a folder, and "All" while choosing.
const SEARCH: Rect = Rect::new(372, 56, 96, 96);
const SORT: Rect = Rect::new(480, 56, 96, 96);
const NEW: Rect = Rect::new(588, 56, 96, 96);
const ALL: Rect = NEW;
const DELETE: Rect = Rect::new(210, 1240, 300, 100);
/// Where grids and file contents begin, below the heading.
const TOP: u32 = 320;
/// A tile of the grid, and the space from one row of them to the next.
const TILE: u32 = 312;
const TALL: u32 = 300;
const STEP: u32 = 324;
/// The card summing up what is stored, and the places under it.
const HERO: Rect = Rect::new(36, 210, 648, 340);
const SHARED: Rect = Rect::new(36, 630, 312, 270);
const CARD: Rect = Rect::new(372, 630, 312, 270);
const SHARED_ALONE: Rect = Rect::new(36, 630, 648, 270);
const SYSTEM: Rect = Rect::new(36, 924, 648, 150);
/// The bar of actions at the bottom.
const BAR: Rect = Rect::new(36, 1216, 648, 128);
/// The box asking for a name, above the keyboard, and the one asking to delete.
const ASK: Rect = Rect::new(36, KEYBOARD - 340, 648, 316);
const SURE: Rect = Rect::new(36, 1028, 648, 316);
const LINE: u32 = 44;
const WHITE: u32 = 0xFF_FFFF;
const DANGER: u32 = 0xE5_484D;
/// Anything larger is listed but not read.
const LARGEST: u64 = 8 << 20;

#[derive(Clone, PartialEq)]
enum Contents {
    Text(String),
    Picture(Picture),
    Unreadable,
}

#[derive(Clone, PartialEq)]
struct Open {
    name: String,
    contents: Contents,
    /// Delete has been tapped once; tapping it again does it.
    sure: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Place {
    Shared,
    Card,
    System,
}

impl Place {
    const ALL: [Self; 3] = [Self::Shared, Self::Card, Self::System];

    fn name(self) -> &'static str {
        match self {
            Self::Shared => "Shared",
            Self::Card => "SD card",
            Self::System => "System",
        }
    }

    fn storage(self, device: &Device) -> Option<Storage> {
        match self {
            Self::Shared => device.shared(),
            Self::Card => device.card(),
            Self::System => device.system_files(),
        }
    }

    /// The colour of its tile, and what it holds.
    fn look(self) -> (u32, &'static str) {
        match self {
            Self::Shared => (0x6D_5BD0, "From your apps"),
            Self::Card => (0x17_9C8B, "Removable storage"),
            Self::System => (0x4A_5568, "Read only"),
        }
    }

    fn read_only(self) -> bool {
        self == Self::System
    }
}

#[derive(Clone, PartialEq)]
struct Entry {
    name: String,
    /// `None` for a folder.
    size: Option<u64>,
    preview: Preview,
}

/// What a tile shows of its file.
#[derive(Clone, PartialEq, Default)]
enum Preview {
    #[default]
    None,
    Picture(Picture),
    Lines(Vec<String>),
}

/// How much is stored in the places that can be changed.
#[derive(Clone, Copy, PartialEq, Default)]
struct Usage {
    files: usize,
    /// Bytes of pictures, of text and of everything else.
    bytes: [u64; 3],
}

#[derive(Clone, Copy, PartialEq, Default)]
enum Sort {
    #[default]
    Name,
    Size,
    Type,
}

/// What was copied or cut, until it is pasted.
#[derive(Clone, PartialEq)]
struct Clipboard {
    place: Place,
    path: Vec<String>,
    names: Vec<String>,
    moving: bool,
}

/// What is being asked before something is done.
#[derive(Clone, PartialEq)]
enum Dialog {
    NewFolder(String),
    Rename { from: String, to: String },
    Delete,
}

#[derive(Clone, PartialEq, Default)]
struct Files {
    /// The places this device has, shown until one is chosen.
    places: Vec<(Place, usize)>,
    place: Option<Place>,
    /// The folders gone into, from the place downwards.
    path: Vec<String>,
    entries: Vec<Entry>,
    usage: Usage,
    open: Option<Open>,
    scroll: u32,
    /// The names chosen, to act on together.
    selected: BTreeSet<String>,
    clipboard: Option<Clipboard>,
    dialog: Option<Dialog>,
    /// What is searched for, while searching.
    query: Option<String>,
    typing: bool,
    sort: Sort,
    /// What the last action came to.
    note: String,
}

fn size(bytes: u64) -> String {
    match bytes {
        0..1024 => format!("{bytes} bytes"),
        1024..0x10_0000 => format!("{} KB", bytes >> 10),
        _ => format!("{:.1} MB", bytes as f64 / f64::from(1 << 20)),
    }
}

fn read(storage: &Storage, name: &str) -> Contents {
    if storage.size(name).is_none_or(|bytes| bytes > LARGEST) {
        return Contents::Unreadable;
    }
    let Ok(Some(bytes)) = storage.read(name) else {
        return Contents::Unreadable;
    };
    if let Some(picture) = Picture::decode(&bytes) {
        return Contents::Picture(picture);
    }
    String::from_utf8(bytes).map_or(Contents::Unreadable, Contents::Text)
}

#[derive(Clone, Copy)]
enum Kind {
    Folder,
    Picture,
    Text,
    Other,
}

impl Kind {
    fn of(entry: &Entry) -> Self {
        if entry.size.is_none() {
            return Self::Folder;
        }
        let extension = entry.name.rsplit_once('.').map_or("", |(_, e)| e);
        match extension.to_ascii_lowercase().as_str() {
            "bmp" | "png" | "jpg" | "jpeg" => Self::Picture,
            "txt" | "md" | "toml" | "conf" | "sh" | "log" => Self::Text,
            _ => Self::Other,
        }
    }

    fn colour(self) -> u32 {
        match self {
            Self::Folder => 0xF0_A030,
            Self::Picture => 0xD9_467A,
            Self::Text => 0x2F_7DD1,
            Self::Other => 0x6B_7285,
        }
    }
}

fn items(count: usize) -> String {
    match count {
        1 => "1 item".into(),
        _ => format!("{count} items"),
    }
}

/// A small picture of the file, for its tile.
fn preview(folder: &Storage, entry: &Entry) -> Preview {
    let small = match Kind::of(entry) {
        Kind::Picture => LARGEST,
        Kind::Text => 64 << 10,
        Kind::Folder | Kind::Other => return Preview::None,
    };
    if entry.size.is_none_or(|bytes| bytes > small) {
        return Preview::None;
    }
    match read(folder, &entry.name) {
        Contents::Picture(picture) => {
            let area = Rect::new(0, 0, 256, 148);
            let mut canvas = Canvas::new(area.width, area.height);
            canvas.fill(area, WHITE);
            picture.draw(&mut canvas, area);
            Preview::Picture(Picture::of(&canvas, area))
        }
        Contents::Text(text) => Preview::Lines(
            text.lines()
                .take(4)
                .map(|line| line.chars().take(40).collect())
                .collect(),
        ),
        Contents::Unreadable => Preview::None,
    }
}

impl Usage {
    /// Adds what is in `folder`, and in the folders a little way inside it.
    fn add(&mut self, folder: &Storage, depth: u8) {
        for name in folder.names().unwrap_or_default() {
            if self.files >= 500 {
                return;
            }
            if let Some(inner) = folder.folder(&name) {
                if depth > 0 {
                    self.add(&inner, depth - 1);
                }
                continue;
            }
            let size = folder.size(&name);
            let entry = Entry {
                name,
                size,
                preview: Preview::None,
            };
            let kind = match Kind::of(&entry) {
                Kind::Picture => 0,
                Kind::Text => 1,
                Kind::Folder | Kind::Other => 2,
            };
            self.files += 1;
            self.bytes[kind] += size.unwrap_or(0);
        }
    }
}

impl Files {
    /// The folder being looked at.
    fn folder(&self, device: &Device) -> Option<Storage> {
        folder_at(device, self.place?, &self.path)
    }

    fn list(&mut self, device: &Device) {
        self.places = Place::ALL
            .into_iter()
            .filter_map(|place| {
                let names = place.storage(device)?.names();
                Some((place, names.map_or(0, |names| names.len())))
            })
            .collect();
        if self.place.is_none() {
            let mut usage = Usage::default();
            for &(place, _) in &self.places {
                if !place.read_only()
                    && let Some(folder) = place.storage(device)
                {
                    usage.add(&folder, 3);
                }
            }
            self.usage = usage;
        }
        let Some(folder) = self.folder(device) else {
            self.entries = Vec::new();
            return;
        };
        let before = std::mem::take(&mut self.entries);
        for name in folder.names().unwrap_or_default() {
            let size = match folder.folder(&name) {
                Some(_) => None,
                None => Some(folder.size(&name).unwrap_or(0)),
            };
            let mut entry = Entry {
                name,
                size,
                preview: Preview::None,
            };
            // Read once, not each time the folder is looked at again.
            entry.preview = before
                .iter()
                .find(|old| old.name == entry.name && old.size == entry.size)
                .map_or_else(|| preview(&folder, &entry), |old| old.preview.clone());
            self.entries.push(entry);
        }
        // Folders first; the names are already in order.
        match self.sort {
            Sort::Name => self.entries.sort_by_key(|e| e.size.is_some()),
            Sort::Size => self
                .entries
                .sort_by_key(|e| (e.size.is_some(), std::cmp::Reverse(e.size))),
            Sort::Type => self.entries.sort_by_key(|e| {
                let kind = e.name.rsplit_once('.').map(|(_, x)| x.to_lowercase());
                (e.size.is_some(), kind)
            }),
        }
        self.selected
            .retain(|name| self.entries.iter().any(|e| &e.name == name));
        self.scroll = self.scroll.min(self.most());
    }

    fn most(&self) -> u32 {
        let rows = self.shown().len().div_ceil(2) as u32;
        let bar = if self.has_bar() { BAR.height } else { 0 };
        (rows * STEP + bar).saturating_sub(HEIGHT - TOP - 80)
    }

    /// Where a tile is, if any of it shows below the heading.
    fn cell(&self, at: usize) -> Option<Rect> {
        let x = 36 + (at % 2) as u32 * (TILE + 24);
        let y = (TOP + (at / 2) as u32 * STEP).checked_sub(self.scroll)?;
        (y + TALL > TOP && y < HEIGHT).then(|| Rect::new(x, y, TILE, TALL))
    }

    fn place_area(&self, place: Place) -> Rect {
        let card = self.places.iter().any(|&(p, _)| p == Place::Card);
        match place {
            Place::Shared if card => SHARED,
            Place::Shared => SHARED_ALONE,
            Place::Card => CARD,
            Place::System => SYSTEM,
        }
    }

    /// The entries the search leaves, in order.
    fn shown(&self) -> Vec<usize> {
        let query = self.query.as_deref().unwrap_or_default().to_lowercase();
        (0..self.entries.len())
            .filter(|&at| self.entries[at].name.to_lowercase().contains(&query))
            .collect()
    }

    fn entry_at(&self, x: i32, y: i32) -> Option<usize> {
        if y < TOP as i32 {
            return None;
        }
        (0..)
            .zip(self.shown())
            .find(|&(cell, _)| self.cell(cell).is_some_and(|a| a.contains(x, y)))
            .map(|(_, at)| at)
    }

    /// A tap on an entry: ticks it while choosing, and otherwise goes into or opens it.
    fn choose(&mut self, at: usize, device: &Device) {
        let name = self.entries[at].name.clone();
        if !self.selected.is_empty() {
            if !self.selected.remove(&name) {
                self.selected.insert(name);
            }
        } else if self.entries[at].size.is_none() {
            println!("[FILES] folder {name}");
            self.path.push(name);
            self.go_to(self.path.len());
        } else if let Some(folder) = self.folder(device) {
            println!("[FILES] opened {name}");
            self.typing = false;
            self.open = Some(Open {
                contents: read(&folder, &name),
                name,
                sure: false,
            });
        }
    }

    fn read_only(&self) -> bool {
        self.place.is_some_and(Place::read_only)
    }

    fn has_bar(&self) -> bool {
        !self.selected.is_empty() || (self.clipboard.is_some() && !self.read_only())
    }

    /// The actions offered at the bottom, and where each is.
    fn actions(&self) -> Vec<(&'static str, Rect)> {
        let names: Vec<&str> = if self.selected.is_empty() {
            match &self.clipboard {
                Some(_) if !self.read_only() => vec!["Cancel", "Paste here"],
                _ => Vec::new(),
            }
        } else if self.read_only() {
            vec!["Copy"]
        } else if self.selected.len() == 1 {
            vec!["Copy", "Move", "Rename", "Delete"]
        } else {
            vec!["Copy", "Move", "Delete"]
        };
        let width = BAR.width / names.len().max(1) as u32;
        (0..)
            .zip(names)
            .map(|(at, name)| {
                let area = Rect::new(BAR.x + at * width, BAR.y, width, BAR.height);
                (name, area)
            })
            .collect()
    }

    /// The parts of the path that can be gone back to: how deep each is, and its chip.
    fn crumbs(&self) -> Vec<(usize, String, Rect)> {
        let Some(place) = self.place else {
            return Vec::new();
        };
        let deep = self.path.len();
        // The place, the folder above and this one.
        let mut depths = vec![0];
        depths.extend((deep.saturating_sub(1)..=deep).filter(|&depth| depth > 0));
        (0..)
            .zip(depths)
            .map(|(at, depth)| {
                let label = match depth.checked_sub(1) {
                    None => place.name().to_owned(),
                    Some(folder) if depth + 1 == deep && depth > 1 => {
                        format!("\u{2026} {}", self.path[folder])
                    }
                    Some(folder) => self.path[folder].clone(),
                };
                (depth, label, Rect::new(36 + at * 224, 236, 200, 56))
            })
            .collect()
    }

    /// Shows the folder `depth` steps down from the place.
    fn go_to(&mut self, depth: usize) {
        self.path.truncate(depth);
        self.entries.clear();
        self.selected.clear();
        self.query = None;
        self.typing = false;
        self.scroll = 0;
    }

    fn paste(&mut self, device: &Device) {
        let Some(clipboard) = self.clipboard.take() else {
            return;
        };
        let from = folder_at(device, clipboard.place, &clipboard.path);
        let (Some(from), Some(to)) = (from, self.folder(device)) else {
            self.note = "Those files are no longer there".into();
            return;
        };
        let same = self.place == Some(clipboard.place) && self.path == clipboard.path;
        if clipboard.moving && same {
            return;
        }
        let done = clipboard.names.iter().try_for_each(|name| {
            from.copy(name, &to)?;
            if clipboard.moving {
                from.remove_all(name)?;
            }
            Ok::<_, std::io::Error>(())
        });
        self.note = match done {
            Ok(()) if clipboard.moving => format!("Moved {}", items(clipboard.names.len())),
            Ok(()) => format!("Copied {}", items(clipboard.names.len())),
            Err(error) => format!("Could not paste: {}", error.kind()),
        };
    }

    fn act(&mut self, action: &str, device: &Device) {
        let names: Vec<String> = self.selected.iter().cloned().collect();
        match action {
            "Copy" | "Move" => {
                let Some(place) = self.place else {
                    return;
                };
                self.clipboard = Some(Clipboard {
                    place,
                    path: self.path.clone(),
                    names,
                    moving: action == "Move",
                });
                self.selected.clear();
                self.note = "Open a folder, then paste".into();
            }
            "Rename" => {
                if let Some(from) = names.into_iter().next() {
                    let to = from.clone();
                    self.dialog = Some(Dialog::Rename { from, to });
                    self.typing = true;
                }
            }
            "Delete" => self.dialog = Some(Dialog::Delete),
            "Paste here" => self.paste(device),
            "Cancel" => self.clipboard = None,
            _ => {}
        }
    }

    /// Does what the dialog asked about.
    fn confirm(&mut self, device: &Device) {
        let (Some(dialog), Some(folder)) = (self.dialog.take(), self.folder(device)) else {
            return;
        };
        self.typing = false;
        let done = match dialog {
            Dialog::NewFolder(name) => folder.create_folder(name.trim()),
            Dialog::Rename { from, to } if from != to.trim() => folder.rename(&from, to.trim()),
            Dialog::Rename { .. } => Ok(()),
            Dialog::Delete => self
                .selected
                .iter()
                .try_for_each(|name| folder.remove_all(name)),
        };
        self.note = match done {
            Ok(()) => String::new(),
            Err(error) => format!("Could not do that: {}", error.kind()),
        };
        self.selected.clear();
    }

    fn tap_dialog(&mut self, x: i32, y: i32, device: &Device) {
        let sheet = if self.dialog == Some(Dialog::Delete) {
            SURE
        } else {
            ASK
        };
        let [cancel, done] = view::buttons(sheet);
        if done.contains(x, y) {
            self.confirm(device);
            self.list(device);
        } else if cancel.contains(x, y) {
            self.dialog = None;
            self.typing = false;
        }
    }
}

fn folder_at(device: &Device, place: Place, path: &[String]) -> Option<Storage> {
    let mut folder = place.storage(device)?;
    for name in path {
        folder = folder.folder(name)?;
    }
    Some(folder)
}

impl App for Files {
    fn draw(&self, screen: &mut Screen<'_>) {
        view::draw(self, screen);
    }

    fn start(&mut self, device: &mut Device) {
        self.list(device);
    }

    fn tap(&mut self, x: i32, y: i32, device: &mut Device) {
        self.note.clear();
        let Some(place) = self.place else {
            let tapped = self
                .places
                .iter()
                .map(|&(place, _)| place)
                .find(|&place| self.place_area(place).contains(x, y));
            if let Some(place) = tapped {
                self.place = Some(place);
                self.go_to(0);
                self.list(device);
                println!("[FILES] place: {}", place.name());
            }
            return;
        };
        if self.dialog.is_some() {
            self.tap_dialog(x, y, device);
            return;
        }
        if let Some(open) = &mut self.open {
            if BACK.contains(x, y) {
                self.back();
            } else if DELETE.contains(x, y) && !place.read_only() {
                if !open.sure {
                    open.sure = true;
                    return;
                }
                let name = open.name.clone();
                if let Some(folder) = self.folder(device)
                    && folder.remove(&name).is_ok()
                {
                    self.open = None;
                    self.list(device);
                    println!("[FILES] deleted: {}", self.entries.len());
                }
            }
            return;
        }
        let action = self.actions().into_iter().find(|(_, a)| a.contains(x, y));
        if let Some((action, _)) = action {
            self.act(action, device);
        } else if BACK.contains(x, y) {
            self.back();
        } else if !self.selected.is_empty() && ALL.contains(x, y) {
            let shown = self.shown();
            self.selected = shown
                .iter()
                .map(|&at| self.entries[at].name.clone())
                .collect();
        } else if self.selected.is_empty() && SEARCH.contains(x, y) {
            self.typing = self.query.is_none();
            self.query = self.query.is_none().then(String::new);
            self.scroll = 0;
        } else if self.selected.is_empty() && SORT.contains(x, y) {
            let (sort, name) = match self.sort {
                Sort::Name => (Sort::Size, "size"),
                Sort::Size => (Sort::Type, "type"),
                Sort::Type => (Sort::Name, "name"),
            };
            self.sort = sort;
            self.note = format!("Sorted by {name}");
        } else if self.selected.is_empty() && NEW.contains(x, y) && !place.read_only() {
            self.dialog = Some(Dialog::NewFolder(String::new()));
            self.typing = true;
        } else if let Some((depth, ..)) = (self.query.is_none() && self.selected.is_empty())
            .then(|| self.crumbs().into_iter().find(|c| c.2.contains(x, y)))
            .flatten()
        {
            println!("[FILES] crumb {depth}");
            self.go_to(depth);
        } else if let Some(at) = self.entry_at(x, y) {
            self.choose(at, device);
        }
        self.list(device);
    }

    fn hold(&mut self, x: i32, y: i32, _device: &mut Device) -> bool {
        if self.place.is_none() || self.open.is_some() || self.dialog.is_some() {
            return false;
        }
        let Some(at) = self.entry_at(x, y) else {
            return false;
        };
        self.typing = false;
        self.selected.insert(self.entries[at].name.clone());
        println!("[FILES] selected: {}", self.selected.len());
        true
    }

    fn drag(&mut self, dy: i32) {
        if self.place.is_some() && self.open.is_none() && self.dialog.is_none() {
            let to = i64::from(self.scroll) - i64::from(dy);
            self.scroll = to.clamp(0, i64::from(self.most())) as u32;
        }
    }

    fn keyboard(&self) -> bool {
        self.typing
    }

    fn typed(&mut self, typed: Typed, device: &mut Device) {
        let text = match &mut self.dialog {
            Some(Dialog::NewFolder(name)) => name,
            Some(Dialog::Rename { to, .. }) => to,
            _ => match &mut self.query {
                Some(query) => query,
                None => return,
            },
        };
        match typed {
            Typed::Char(c) if text.chars().count() < 60 => text.push(c),
            Typed::Char(_) => {}
            Typed::Delete => {
                text.pop();
            }
            Typed::Enter if self.dialog.is_some() => {
                self.confirm(device);
                self.list(device);
            }
            Typed::Enter => self.typing = false,
        }
        self.scroll = 0;
    }

    /// Leaves whatever was last entered.
    fn back(&mut self) -> bool {
        let went = if self.dialog.take().is_some() {
            self.typing = false;
            true
        } else if self.open.take().is_some() {
            true
        } else if !self.selected.is_empty() {
            self.selected.clear();
            true
        } else if self.query.take().is_some() {
            self.typing = false;
            true
        } else if !self.path.is_empty() {
            self.go_to(self.path.len() - 1);
            true
        } else if self.place.take().is_some() {
            self.entries.clear();
            true
        } else {
            false
        };
        self.scroll = 0;
        if went {
            println!("[FILES] back");
        }
        went
    }

    // Others add to the folders while this one is away. Also runs after going back.
    fn update(&mut self, device: &mut Device) {
        let before = self.entries.len();
        self.list(device);
        if before != self.entries.len() {
            println!("[FILES] listed: {}", self.entries.len());
        }
    }
}

fn main() {
    rd_sdk::run(Files::default())
}
