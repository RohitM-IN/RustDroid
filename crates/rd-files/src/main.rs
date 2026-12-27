//! Files: the shared folder and the SD card, to browse and manage, and the system's own files,
//! to read and copy from.

mod disk;
mod doc;
mod jobs;
mod open;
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
use std::time::Duration;

/// Anything larger is listed but not decoded.
const LARGEST: u64 = 8 << 20;
const FAVOURITES: &str = "favourites";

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
    // Howard Hinnant's civil-from-days, for dates after 1970.
    let day = seconds / 86_400 + 719_468;
    let era = day / 146_097;
    let of_era = day % 146_097;
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let shifted = (5 * of_year + 2) / 153;
    let day = of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 {
        shifted + 3
    } else {
        shifted - 9
    };
    let year = year + era * 400 + u64::from(month <= 2);
    format!("{year}-{month:02}-{day:02}")
}

fn picture(item: &Item) -> Option<Picture> {
    (item.size <= LARGEST)
        .then(|| std::fs::read(&item.path).ok())
        .flatten()
        .and_then(|bytes| Picture::decode(&bytes))
}

fn preview(item: &Item) -> Preview {
    match Kind::of(item) {
        Kind::Picture => {
            let Some(full) = picture(item) else {
                return Preview::None;
            };
            let area = Rect::new(0, 0, 256, 148);
            let mut canvas = Canvas::new(area.width, area.height);
            canvas.fill(area, view::WHITE);
            full.draw(&mut canvas, area);
            Preview::Picture(Same::new(Picture::of(&canvas, area)))
        }
        Kind::Text => {
            // Only the beginning, however long it is.
            let mut start = Vec::new();
            if let Ok(file) = std::fs::File::open(&item.path) {
                let _ = io::Read::read_to_end(&mut io::Read::take(file, 4096), &mut start);
            }
            let text = String::from_utf8_lossy(&start);
            let lines = text.lines().take(4);
            Preview::Lines(Rc::new(
                lines.map(|line| line.chars().take(40).collect()).collect(),
            ))
        }
        _ => Preview::None,
    }
}

impl Files {
    /// The folder being looked at, if it is one.
    fn folder(&self) -> Option<PathBuf> {
        match &self.at {
            At::Folder(root, rest) => Some(self.roots.dir(*root).join(rest)),
            _ => None,
        }
    }

    fn read_only(&self) -> bool {
        matches!(self.at, At::Folder(root, _) if root.read_only())
    }

    /// Whether `path` is somewhere that can be changed.
    fn writable(&self, path: &Path) -> bool {
        self.roots
            .locate(path)
            .is_some_and(|(root, _)| !root.read_only())
    }

    /// Everything in the places that can be changed.
    fn everything(&self) -> Vec<Item> {
        let mut found = Vec::new();
        for root in Root::YOURS {
            disk::walk(self.roots.dir(root), 5000, &mut found);
        }
        found
    }

    /// Looks again at what the screen shows.
    fn reload(&mut self) {
        let query = self.query.as_deref().unwrap_or_default().to_lowercase();
        let mut found = match &self.at {
            At::Home => {
                self.summarise();
                Vec::new()
            }
            At::Folder(..) => {
                let folder = self.folder().unwrap_or_default();
                if query.is_empty() {
                    disk::list(&folder)
                } else {
                    let mut below = Vec::new();
                    disk::walk(&folder, 5000, &mut below);
                    below
                }
            }
            At::Category(category) => {
                let mut found = self.everything();
                found.retain(|item| match category {
                    Category::Pictures => Kind::of(item) == Kind::Picture,
                    Category::Text => Kind::of(item) == Kind::Text,
                    Category::Archives => Kind::of(item) == Kind::Archive,
                    Category::Recent => !item.folder,
                });
                if *category == Category::Recent {
                    found.sort_by_key(|item| std::cmp::Reverse(item.changed));
                    found.truncate(30);
                }
                found
            }
            At::Favourites => self
                .favourites
                .iter()
                .filter_map(|path| Item::at(path.clone()))
                .collect(),
            At::Bin => disk::discarded(&self.roots),
            At::Storage => {
                self.measure();
                Vec::new()
            }
        };
        found.retain(|item| item.name.to_lowercase().contains(&query));
        if self.at != At::Category(Category::Recent) {
            match self.sort {
                Sort::Name => {}
                Sort::Size => found.sort_by_key(|i| (!i.folder, std::cmp::Reverse(i.size))),
                Sort::Date => found.sort_by_key(|i| (!i.folder, std::cmp::Reverse(i.changed))),
            }
        }
        self.selected
            .retain(|path| found.iter().any(|item| &item.path == path));
        if *self.items != found {
            self.items = Rc::new(found);
        }
        self.scroll = self.scroll.min(self.most());
    }

    fn summarise(&mut self) {
        let mut summary = Summary::default();
        for root in Root::ALL {
            if self.roots.has(root) {
                let count = disk::list(self.roots.dir(root)).len();
                summary.places.push((root, count));
            }
        }
        for item in self.everything().iter().filter(|item| !item.folder) {
            let kind = match Kind::of(item) {
                Kind::Picture => 0,
                Kind::Text => 1,
                Kind::Archive => 2,
                Kind::Folder | Kind::Other => 3,
            };
            summary.files += 1;
            summary.bytes[kind] += item.size;
        }
        self.summary = summary;
    }

    fn measure(&mut self) {
        let mut biggest: Vec<(Item, u64)> = Vec::new();
        for root in Root::YOURS {
            for item in disk::list(self.roots.dir(root)) {
                if item.folder {
                    let (_, bytes) = disk::total(&item.path);
                    biggest.push((item, bytes));
                }
            }
        }
        for item in self.everything().into_iter().filter(|item| !item.folder) {
            let bytes = item.size;
            biggest.push((item, bytes));
        }
        biggest.sort_by_key(|(_, bytes)| std::cmp::Reverse(*bytes));
        biggest.truncate(7);
        self.usage.biggest = biggest;
    }

    /// Shows another screen.
    fn go(&mut self, at: At) {
        self.at = at;
        self.scroll = 0;
        self.selected.clear();
        self.selecting = false;
        self.query = None;
        self.typing = false;
        self.items = Rc::default();
        self.reload();
    }

    /// Reads the previews of what can be seen.
    fn load_previews(&mut self) {
        if self.rows || self.open.is_some() {
            return;
        }
        let items = Rc::clone(&self.items);
        for (at, item) in items.iter().enumerate() {
            let known = self.previews.get(&item.path);
            if self.cell(at).is_some() && known.is_none_or(|(when, _)| *when != item.changed) {
                if self.previews.len() > 200 {
                    self.previews.clear();
                }
                self.previews
                    .insert(item.path.clone(), (item.changed, preview(item)));
            }
        }
    }

    fn keep_favourites(&self, storage: &Storage) {
        let lines: Vec<String> = self
            .favourites
            .iter()
            .filter_map(|path| path.to_str().map(str::to_owned))
            .collect();
        if let Err(error) = storage.write(FAVOURITES, lines.join("\n").as_bytes()) {
            println!("[FILES] cannot keep favourites: {error}");
        }
    }

    fn begin(&mut self, job: io::Result<Job>) {
        match job {
            Ok(job) => {
                self.progress = (0, job.total);
                self.job = Some(Same::new(RefCell::new(job)));
            }
            Err(error) => self.failed(&error),
        }
    }

    fn failed(&mut self, error: &io::Error) {
        self.note = format!("Could not do that: {error}");
    }

    /// Does a part of the work under way.
    fn work(&mut self) {
        let Some(job) = self.job.clone() else {
            return;
        };
        let done = job.0.borrow_mut().work(Duration::from_millis(40));
        let job = job.0.borrow();
        self.progress = (job.done, job.total);
        match done {
            Ok(false) => return,
            Ok(true) => self.note = "Done".into(),
            Err(ref error) => self.failed(error),
        }
        let worked = done.is_ok();
        drop(job);
        self.job = None;
        if let Some(Opened::Text(editor)) = &mut self.open {
            if worked {
                editor.saved();
                self.note = "Saved".into();
                if self.leaving {
                    self.open = None;
                }
            }
            self.leaving = false;
        }
        println!("[FILES] {}", self.note);
        self.reload();
    }

    fn open_item(&mut self, item: &Item) {
        self.typing = false;
        let writable = self.writable(&item.path);
        println!("[FILES] opened {}", item.name);
        self.open = Some(match Kind::of(item) {
            Kind::Picture => {
                let pictures = self
                    .items
                    .iter()
                    .filter(|other| Kind::of(other) == Kind::Picture)
                    .map(|other| other.path.clone())
                    .collect::<Vec<_>>();
                Opened::Picture(Viewer::new(pictures, &item.path))
            }
            Kind::Archive => Opened::archive(&item.path),
            _ => match Editor::load(&item.path, writable) {
                Some(editor) => Opened::Text(editor),
                None => Opened::Other(item.clone()),
            },
        });
    }

    fn details(&mut self, paths: &[PathBuf]) {
        let mut rows = Vec::new();
        if let [path] = paths
            && let Some(item) = Item::at(path.clone())
        {
            rows.push(("Name", item.name.clone()));
            rows.push(("Type", Kind::of(&item).name().into()));
            let parent = path.parent().unwrap_or(path);
            rows.push(("In", self.roots.describe(parent)));
            rows.push(("Changed", date(item.changed)));
        }
        let (files, bytes) = paths
            .iter()
            .map(|path| disk::total(path))
            .fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
        rows.push(("Size", size(bytes)));
        if files != 1 {
            rows.push(("Files", files.to_string()));
        }
        self.dialog = Some(Dialog::Details(rows));
    }

    /// The choices behind the "more" button.
    fn menu(&self) -> Vec<&'static str> {
        let mut options = Vec::new();
        if self.selecting {
            let one = self.selected.len() == 1;
            let only = self.selected.first().and_then(|p| Item::at(p.clone()));
            if one && !self.read_only() {
                options.push("Rename");
            }
            options.push("Details");
            if !self.read_only() {
                options.push("Compress to zip");
            }
            if let Some(item) = only.filter(|_| one) {
                if Kind::of(&item) == Kind::Text && self.writable(&item.path) {
                    options.push("Open in Notes");
                }
                if item.folder {
                    options.push(if self.favourites.contains(&item.path) {
                        "Remove from favourites"
                    } else {
                        "Add to favourites"
                    });
                }
            }
            return options;
        }
        if self.at == At::Bin {
            return vec!["Empty recycle bin"];
        }
        if let Some(folder) = self.folder()
            && !self.read_only()
        {
            options.extend(["New folder", "New text file"]);
            options.push(if self.favourites.contains(&folder) {
                "Remove from favourites"
            } else {
                "Add to favourites"
            });
        }
        options.push("Select");
        options.push(if self.rows {
            "View as grid"
        } else {
            "View as list"
        });
        options.push(match self.sort {
            Sort::Name => "Sort by size",
            Sort::Size => "Sort by date",
            Sort::Date => "Sort by name",
        });
        if self.folder().is_some() {
            options.push("Folder details");
        }
        options
    }

    fn choose(&mut self, option: &str, device: &mut Device) {
        let chosen: Vec<PathBuf> = self.selected.iter().cloned().collect();
        let here = self.folder();
        match option {
            "New folder" => self.name_something(Naming::Folder, String::new()),
            "New text file" => self.name_something(Naming::File, String::new()),
            "Rename" => {
                if let Some(path) = chosen.into_iter().next() {
                    let name = path.file_name().unwrap_or_default();
                    let name = name.to_string_lossy().into_owned();
                    self.name_something(Naming::Rename(path), name);
                }
            }
            "Compress to zip" => self.name_something(Naming::Archive(chosen), "Archive".into()),
            "Details" => self.details(&chosen),
            "Folder details" => {
                if let Some(folder) = here {
                    self.details(&[folder]);
                }
            }
            "Open in Notes" => {
                if let Some(path) = chosen.first().and_then(|p| p.to_str())
                    && !device.open_in("com.rustdroid.notes", path)
                {
                    self.note = "Notes could not be opened".into();
                }
            }
            "Add to favourites" | "Remove from favourites" => {
                let folder = if self.selecting {
                    chosen.into_iter().next()
                } else {
                    here
                };
                if let Some(folder) = folder {
                    if let Some(at) = self.favourites.iter().position(|f| f == &folder) {
                        self.favourites.remove(at);
                        self.note = "Removed from favourites".into();
                    } else {
                        self.favourites.push(folder);
                        self.note = "Added to favourites".into();
                    }
                    self.keep_favourites(&device.storage());
                }
            }
            "Select" => self.selecting = true,
            "View as grid" | "View as list" => {
                self.rows = !self.rows;
                self.scroll = 0;
            }
            "Sort by name" | "Sort by size" | "Sort by date" => {
                self.sort = match self.sort {
                    Sort::Name => Sort::Size,
                    Sort::Size => Sort::Date,
                    Sort::Date => Sort::Name,
                };
                self.note = format!("Sorted by {}", self.sort.name());
            }
            "Empty recycle bin" => self.dialog = Some(Dialog::Confirm(Sure::EmptyBin)),
            _ => {}
        }
    }

    fn name_something(&mut self, naming: Naming, name: String) {
        self.dialog = Some(Dialog::Name(naming, name));
        self.typing = true;
    }

    /// Does what was asked about.
    fn confirm(&mut self) {
        let Some(dialog) = self.dialog.take() else {
            return;
        };
        self.typing = false;
        match dialog {
            Dialog::Name(naming, name) => self.named(naming, name.trim()),
            Dialog::Confirm(sure) => {
                let paths = match sure {
                    Sure::Delete(paths) => paths,
                    Sure::EmptyBin => disk::discarded(&self.roots)
                        .into_iter()
                        .map(|item| item.path)
                        .collect(),
                };
                // Each is in a place of its own in the bin, which goes with it.
                let slots: Vec<PathBuf> = paths
                    .iter()
                    .filter_map(|path| path.parent().map(Path::to_owned))
                    .collect();
                self.selected.clear();
                self.selecting = false;
                self.begin(Ok(Job::delete(&slots)));
            }
            Dialog::Unsaved => {
                if let Some(Opened::Text(editor)) = &self.open {
                    let job = editor.save();
                    self.leaving = true;
                    self.begin(job);
                }
            }
            Dialog::Menu(_) | Dialog::Details(_) => {}
        }
        self.reload();
    }

    fn named(&mut self, naming: Naming, name: &str) {
        if !disk::valid_name(name) {
            self.note = "That is not a file name".into();
            return;
        }
        let Some(folder) = self.folder() else {
            // Renaming and packing also work from the other lists.
            let parent = match &naming {
                Naming::Rename(path) => path.parent().map(Path::to_owned),
                Naming::Archive(paths) => {
                    paths.first().and_then(|p| p.parent()).map(Path::to_owned)
                }
                Naming::Folder | Naming::File => None,
            };
            if let Some(parent) = parent {
                self.named_in(&parent, naming, name);
            }
            return;
        };
        self.named_in(&folder, naming, name);
    }

    fn named_in(&mut self, folder: &Path, naming: Naming, name: &str) {
        let done = match naming {
            Naming::Folder => std::fs::create_dir(folder.join(name)),
            Naming::File => {
                let name = if name.contains('.') {
                    name.to_owned()
                } else {
                    format!("{name}.txt")
                };
                let path = folder.join(name);
                std::fs::File::create_new(&path).map(|_| {
                    self.open = Editor::load(&path, true).map(Opened::Text);
                    self.typing = true;
                })
            }
            Naming::Rename(path) => disk::rename(&path, name),
            Naming::Archive(paths) => {
                let target = disk::free(folder, &format!("{name}.zip"));
                self.begin(Job::pack(&paths, &target));
                Ok(())
            }
        };
        match done {
            Ok(()) => self.selected.clear(),
            Err(error) => self.failed(&error),
        }
        self.selecting = false;
    }

    /// The actions offered at the bottom.
    fn actions(&self) -> Vec<&'static str> {
        if self.selecting {
            if self.at == At::Bin {
                vec!["Restore", "Delete"]
            } else if self.read_only() {
                vec!["Copy", "More"]
            } else {
                vec!["Copy", "Move", "Delete", "More"]
            }
        } else if self.clipboard.is_some() && self.folder().is_some() && !self.read_only() {
            vec!["Cancel", "Paste here"]
        } else {
            Vec::new()
        }
    }

    fn act(&mut self, action: &str) {
        let chosen: Vec<PathBuf> = self.selected.iter().cloned().collect();
        if chosen.is_empty() && !matches!(action, "Cancel" | "Paste here") {
            self.note = "Choose something first".into();
            return;
        }
        match action {
            "Copy" | "Move" => {
                self.clipboard = Some(Clipboard {
                    paths: chosen,
                    moving: action == "Move",
                });
                self.selected.clear();
                self.selecting = false;
                self.note = "Open a folder, then paste".into();
            }
            "Delete" if self.at == At::Bin => {
                self.dialog = Some(Dialog::Confirm(Sure::Delete(chosen)));
            }
            "Delete" => {
                let done = chosen
                    .iter()
                    .filter(|path| self.writable(path))
                    .try_for_each(|path| disk::discard(&self.roots, path));
                match done {
                    Ok(()) => self.note = "Moved to the recycle bin".into(),
                    Err(error) => self.failed(&error),
                }
                self.selecting = false;
                println!("[FILES] discarded");
            }
            "Restore" => {
                let done = chosen
                    .iter()
                    .try_for_each(|path| disk::restore(&self.roots, path));
                match done {
                    Ok(()) => self.note = "Restored".into(),
                    Err(error) => self.failed(&error),
                }
                self.selecting = false;
            }
            "More" => self.dialog = Some(Dialog::Menu(self.menu())),
            "Cancel" => self.clipboard = None,
            "Paste here" => {
                if let (Some(clipboard), Some(folder)) = (self.clipboard.take(), self.folder()) {
                    self.begin(Job::copy(&clipboard.paths, &folder, clipboard.moving));
                }
            }
            _ => {}
        }
    }

    /// Goes where a part of the path leads: `None` is home.
    fn go_to(&mut self, depth: Option<usize>) {
        match (depth, &self.at) {
            (None, _) => self.go(At::Home),
            (Some(deep), At::Folder(root, rest)) => {
                let (root, rest) = (*root, rest.iter().take(deep).collect());
                println!("[FILES] crumb {deep}");
                self.go(At::Folder(root, rest));
            }
            // Already there.
            _ => {}
        }
    }

    fn tap_home(&mut self, x: i32, y: i32) {
        if view::HERO.contains(x, y) {
            self.go(At::Storage);
        } else if let Some(at) = (0..4).find(|&at| view::chip(at).contains(x, y)) {
            self.go(At::Category(Category::ALL[at]));
        } else if view::FAVOURITES_TILE.contains(x, y) {
            self.go(At::Favourites);
        } else if view::BIN_TILE.contains(x, y) {
            self.go(At::Bin);
        } else if let Some(root) = Root::ALL
            .into_iter()
            .find(|&root| self.roots.has(root) && self.place_area(root).contains(x, y))
        {
            println!("[FILES] place: {}", root.name());
            self.go(At::Folder(root, PathBuf::new()));
        }
    }

    fn tap_dialog(&mut self, x: i32, y: i32, device: &mut Device) {
        match self.dialog.clone() {
            Some(Dialog::Menu(options)) => {
                let option =
                    (0..options.len()).find(|&at| view::option(options.len(), at).contains(x, y));
                self.dialog = None;
                if let Some(at) = option {
                    self.choose(options[at], device);
                    self.reload();
                }
            }
            Some(Dialog::Details(_)) => self.dialog = None,
            Some(dialog) => {
                let [cancel, done] = view::buttons(view::sheet(&dialog));
                if done.contains(x, y) {
                    self.confirm();
                } else if cancel.contains(x, y) {
                    self.dialog = None;
                    self.typing = false;
                    // Not saving is leaving.
                    if dialog == Dialog::Unsaved {
                        self.open = None;
                    }
                }
            }
            None => {}
        }
    }
}

impl App for Files {
    fn draw(&self, screen: &mut Screen<'_>) {
        view::draw(self, screen);
    }

    fn start(&mut self, device: &mut Device) {
        let kept = device.storage().read(FAVOURITES).ok().flatten();
        let kept = String::from_utf8(kept.unwrap_or_default()).unwrap_or_default();
        self.favourites = kept.lines().map(PathBuf::from).collect();
        self.reload();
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

    fn swiped(&mut self, dx: i32, dy: i32) {
        if let Some(Opened::Picture(viewer)) = &mut self.open
            && dx.abs() > 120
            && dx.abs() > dy.abs() * 2
        {
            viewer.swiped(if dx < 0 { 1 } else { -1 });
        }
    }

    fn keyboard(&self) -> bool {
        self.typing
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
    fn update(&mut self, _device: &mut Device) {
        if self.job.is_some() {
            self.work();
            return;
        }
        let still = self.open.is_none() && self.dialog.is_none() && self.query.is_none();
        if still && matches!(self.at, At::Home | At::Folder(..)) {
            self.reload();
        }
        self.load_previews();
    }
}

impl Files {
    fn tap_open(&mut self, x: i32, y: i32) {
        let writable = |path: &Path| self.writable(path);
        match &self.open {
            Some(Opened::Picture(viewer)) => {
                let path = viewer.path();
                let delete = writable(&path) && view::VIEW_DELETE.contains(x, y);
                let Some(Opened::Picture(viewer)) = &mut self.open else {
                    return;
                };
                if view::ZOOM_OUT.contains(x, y) {
                    viewer.zoom_by(false);
                } else if view::ZOOM_IN.contains(x, y) {
                    viewer.zoom_by(true);
                } else if delete {
                    match disk::discard(&self.roots, &path) {
                        Ok(()) => {
                            self.open = None;
                            self.note = "Moved to the recycle bin".into();
                            self.reload();
                        }
                        Err(error) => self.failed(&error),
                    }
                }
            }
            Some(Opened::Text(editor)) => {
                let save = editor.unsaved && view::SAVE.contains(x, y);
                let Some(Opened::Text(editor)) = &mut self.open else {
                    return;
                };
                let bottom = if self.typing { KEYBOARD } else { HEIGHT };
                if self.typing && view::DONE.contains(x, y) {
                    self.typing = false;
                } else if save {
                    let job = editor.save();
                    self.typing = false;
                    self.begin(job);
                } else if view::track(bottom).contains(x, y) {
                    editor.jump(y as u32 - view::PAGE, bottom - view::PAGE);
                } else if y >= view::PAGE as i32 && editor.writable {
                    editor.place_cursor(x, y);
                    self.typing = true;
                }
            }
            Some(Opened::Archive(path, _)) => {
                if view::EXTRACT.contains(x, y) && writable(path) {
                    let path = path.clone();
                    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
                    let folder = disk::free(path.parent().unwrap_or(&path), &stem);
                    self.open = None;
                    self.begin(Job::unpack(&path, &folder));
                }
            }
            Some(Opened::Other(item)) if view::EXTRACT.contains(x, y) => {
                let path = item.path.clone();
                self.details(&[path]);
            }
            Some(Opened::Other(_)) | None => {}
        }
    }

    fn tap_list(&mut self, x: i32, y: i32, device: &mut Device) {
        if self.at == At::Storage {
            if let Some(crumb) = self.crumbs().into_iter().find(|c| c.2.contains(x, y)) {
                self.go_to(crumb.0);
            } else if view::FREE.contains(x, y) && self.usage.free.is_empty() {
                device.ask(Permission::StorageInfo);
                self.usage.free = device.volumes().unwrap_or_default();
            } else if let Some(at) =
                (0..self.usage.biggest.len()).find(|&at| view::big(at).contains(x, y))
            {
                let item = self.usage.biggest[at].0.clone();
                match self.roots.locate(&item.path) {
                    Some((root, rest)) if item.folder => self.go(At::Folder(root, rest)),
                    _ => self.open_item(&item),
                }
            }
            return;
        }
        let actions = self.actions();
        let action = (0..actions.len()).find(|&at| view::action(actions.len(), at).contains(x, y));
        if let Some(at) = action {
            self.act(actions[at]);
            if self.dialog.is_none() && self.job.is_none() {
                self.reload();
            }
        } else if self.selecting && view::MORE.contains(x, y) {
            self.selected = self.items.iter().map(|item| item.path.clone()).collect();
        } else if !self.selecting && view::MORE.contains(x, y) {
            self.typing = false;
            self.dialog = Some(Dialog::Menu(self.menu()));
        } else if !self.selecting && view::SEARCH.contains(x, y) {
            self.typing = self.query.is_none();
            self.query = self.query.is_none().then(String::new);
            self.scroll = 0;
            self.reload();
        } else if let Some((depth, _, _)) = self
            .crumbs()
            .into_iter()
            .find(|crumb| self.query.is_none() && !self.selecting && crumb.2.contains(x, y))
        {
            self.go_to(depth);
        } else if let Some(at) = self.entry_at(x, y) {
            let item = self.items[at].clone();
            if self.selecting {
                if !self.selected.remove(&item.path) {
                    self.selected.insert(item.path);
                }
            } else if self.at == At::Bin {
                self.selecting = true;
                self.selected.insert(item.path);
            } else if item.folder {
                if let Some((root, rest)) = self.roots.locate(&item.path) {
                    println!("[FILES] folder {}", item.name);
                    self.go(At::Folder(root, rest));
                }
            } else {
                self.open_item(&item);
            }
        } else if y >= KEYBOARD.min(HEIGHT) as i32 {
            self.typing = false;
        }
    }
}

fn main() {
    rd_sdk::run(Files::default())
}
