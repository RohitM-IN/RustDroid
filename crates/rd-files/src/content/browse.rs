//! What is on screen: where it is, what is listed there, and the work under way.

use crate::*;

pub(crate) fn picture(item: &Item) -> Option<Picture> {
    let ending = item
        .path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default();
    let jpeg = ["jpg", "jpeg"]
        .iter()
        .any(|j| ending.eq_ignore_ascii_case(j));
    let largest = if jpeg { LARGEST_JPEG } else { LARGEST };
    (item.size <= largest)
        .then(|| std::fs::read(&item.path).ok())
        .flatten()
        .and_then(|bytes| Picture::decode(&bytes))
}

/// A picture as a tile shows it: on white, at the size of the tile's top.
fn framed(full: &Picture) -> Preview {
    let area = Rect::new(0, 0, rd_sdk::sized(256), rd_sdk::sized(148));
    let mut canvas = Canvas::new(area.width, area.height);
    canvas.fill(area, view::WHITE);
    full.draw(&mut canvas, area);
    Preview::Picture(Image::new(Picture::of(&canvas, area)))
}

fn preview(item: &Item) -> Preview {
    match Kind::of(item) {
        Kind::Picture => picture(item).map_or(Preview::None, |full| framed(&full)),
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

/// Whether the media service has thumbnails of files here: the places applications share.
fn in_library(path: &Path) -> bool {
    path.starts_with("/shared") || path.starts_with("/sdcard")
}

#[derive(Default)]
struct Kept {
    /// The previews read so far, each with when its file last changed.
    known: BTreeMap<PathBuf, (u64, Preview)>,
    /// Pictures on screen whose thumbnail is still to be asked for.
    wanted: Vec<Item>,
}

impl Kept {
    fn keep(&mut self, item: &Item, preview: Preview) {
        if self.known.len() > 200 {
            self.known.clear();
        }
        self.known
            .insert(item.path.clone(), (item.changed, preview));
    }
}

/// What the files on screen look like. They say nothing about the state, so never make two
/// states differ.
#[derive(Clone, Default)]
pub(crate) struct Previews(Rc<RefCell<Kept>>);

impl PartialEq for Previews {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Previews {
    /// What `item` looks like. A shared picture has none until [`Previews::fetch`] has asked for
    /// it, as drawing cannot; anything else is read the first time it is asked for.
    pub(crate) fn of(&self, item: &Item) -> Preview {
        let mut kept = self.0.borrow_mut();
        if let Some((when, preview)) = kept.known.get(&item.path)
            && *when == item.changed
        {
            return preview.clone();
        }
        if Kind::of(item) == Kind::Picture && in_library(&item.path) {
            if !kept.wanted.iter().any(|wanted| wanted.path == item.path) {
                kept.wanted.push(item.clone());
            }
            return Preview::None;
        }
        let preview = preview(item);
        kept.keep(item, preview.clone());
        preview
    }

    /// Whether a thumbnail is still to be asked for.
    pub(crate) fn waiting(&self) -> bool {
        !self.0.borrow().wanted.is_empty()
    }

    /// Gets one of the thumbnails wanted, so that the screen is not kept waiting. `true` if
    /// there is now more to show.
    pub(crate) fn fetch(&self, device: &mut Device) -> bool {
        let mut kept = self.0.borrow_mut();
        let Some(item) = kept.wanted.pop() else {
            return false;
        };
        let small = item.path.to_str().map(|path| device.thumbnail(path));
        let preview = match small {
            Some(Thumbnail::Made(small)) => {
                println!("[FILES] thumbnail of {}", item.name);
                framed(&small)
            }
            Some(Thumbnail::None) => Preview::None,
            // The service may not know a file only just made, so it is read here instead.
            Some(Thumbnail::Unknown) | None => preview(&item),
        };
        kept.keep(&item, preview);
        true
    }
}

impl Files {
    /// The folder being looked at, if it is one.
    pub(crate) fn folder(&self) -> Option<PathBuf> {
        match &self.at {
            At::Folder(root, rest) => Some(self.roots.dir(*root).join(rest)),
            _ => None,
        }
    }

    pub(crate) fn read_only(&self) -> bool {
        matches!(self.at, At::Folder(root, _) if root.read_only())
    }

    /// Whether `path` is somewhere that can be changed.
    pub(crate) fn writable(&self, path: &Path) -> bool {
        self.roots
            .locate(path)
            .is_some_and(|(root, _)| !root.read_only())
    }

    /// Asks the index whether anything has changed, and takes what it now has.
    pub(crate) fn consult(&mut self, device: &mut Device) {
        let version = device.files_version();
        if version.is_some() && version == self.index.as_ref().map(|(known, _)| *known) {
            return;
        }
        let latest = version.and_then(|_| device.files());
        self.stale |= latest.is_some();
        self.index = latest.map(|(version, entries)| {
            let items: Vec<Item> = entries.into_iter().filter_map(Item::indexed).collect();
            println!("[FILES] index: {} items", items.len());
            (version, Same::new(items))
        });
    }

    /// Everything in the places that can be changed.
    pub(crate) fn everything(&self) -> Vec<Item> {
        if let Some((_, items)) = &self.index {
            return items.0.to_vec();
        }
        let mut found = Vec::new();
        for root in Root::YOURS {
            disk::walk(self.roots.dir(root), 5000, &mut found);
        }
        found
    }

    /// Looks again at what the screen shows.
    pub(crate) fn reload(&mut self) {
        self.stale = false;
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
                // The index may be a moment behind what was just done here.
                found.retain(|item| item.path.symlink_metadata().is_ok());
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
    }

    pub(crate) fn summarise(&mut self) {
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
        self.overviewed = Some(Instant::now());
    }

    pub(crate) fn measure(&mut self) {
        let mut biggest: Vec<(Item, u64)> = Vec::new();
        let everything = self.everything();
        for root in Root::YOURS {
            for item in disk::list(self.roots.dir(root)) {
                if item.folder {
                    let within = everything.iter().filter(|other| !other.folder);
                    let within = within.filter(|other| other.path.starts_with(&item.path));
                    let bytes = within.map(|other| other.size).sum();
                    biggest.push((item, bytes));
                }
            }
        }
        for item in everything.into_iter().filter(|item| !item.folder) {
            let bytes = item.size;
            biggest.push((item, bytes));
        }
        biggest.sort_by_key(|(_, bytes)| std::cmp::Reverse(*bytes));
        biggest.truncate(7);
        self.usage.biggest = biggest;
    }

    /// Shows another screen.
    pub(crate) fn go(&mut self, at: At) {
        self.at = at;
        self.selected.clear();
        self.selecting = false;
        self.query = None;
        self.typing = false;
        self.items = Rc::default();
        self.reload();
    }

    pub(crate) fn keep_favourites(&self, storage: &Storage) {
        let lines: Vec<String> = self
            .favourites
            .iter()
            .filter_map(|path| path.to_str().map(str::to_owned))
            .collect();
        if let Err(error) = storage.write(FAVOURITES, lines.join("\n").as_bytes()) {
            println!("[FILES] cannot keep favourites: {error}");
        }
    }

    pub(crate) fn begin(&mut self, job: io::Result<Job>) {
        match job {
            Ok(job) => {
                self.progress = (0, job.total);
                self.job = Some(Same::new(RefCell::new(job)));
            }
            Err(error) => self.failed(&error),
        }
    }

    pub(crate) fn failed(&mut self, error: &io::Error) {
        self.note = format!("Could not do that: {error}");
    }

    /// Does a part of the work under way.
    pub(crate) fn work(&mut self) {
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

    pub(crate) fn open_item(&mut self, item: &Item) {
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

    pub(crate) fn details(&mut self, paths: &[PathBuf]) {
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
}
