//! What the store knows and what choosing does.

use crate::art::Pictures;
use crate::catalogue::{self, Entry, File, Icons, Source, Waiting};
use crate::page;
use crate::store::{self, Offer};
use rd_interfaces::{config, packages};
use rd_sdk::Device;
use rd_sdk::design::{App, Page};
use rd_ui::Typeface;
use rd_ui::icons::Pack;
use rd_ui::theme::{self, HomeStyle, Theme};
use std::io::Write;
use std::os::fd::AsFd;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The service's own folder, where downloaded and imported files are kept.
const SAVED: &str = "/data/rd-themes";
/// Where installed packages are.
const APPS: &str = "/data/apps";
/// Where a file to import may have been put.
const SHARED: [&str; 2] = ["/data/shared", "/sdcard"];
/// The setting that says which store to ask, as `host:port`.
const STORE: &str = "themes.store";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Featured,
    Themes,
    Wallpapers,
    Icons,
    Fonts,
    Home,
}

/// Which themes the Themes tab shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Filter {
    #[default]
    All,
    /// What the store offers.
    New,
    Dark,
    Light,
}

/// What can be looked at and applied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum What {
    Theme(String),
    /// A theme's wallpaper and colours, with the icons and home screen in force.
    Wallpaper(String),
    Icons(Pack),
    Font(Typeface),
    Home(HomeStyle),
}

#[derive(Debug, Clone)]
pub enum Message {
    Tab(Tab),
    Filter(Filter),
    /// The store, or what this device has.
    Mine(bool),
    Search(String),
    Open(What),
    Close,
    Apply,
    Download,
    Remove,
    /// Takes in a file found on shared storage.
    Import(String),
    /// Downloads and installs a theme app.
    Install(String),
    /// Asks whether to remove one.
    AskUninstall(String),
    Uninstall(String),
    Dismiss,
    Retry,
    Light(bool),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub enum Reach {
    /// No setting names a store.
    #[default]
    None,
    Asking,
    Reached,
    Failed,
}

/// A theme app, in the store or on the device.
#[derive(Debug, Clone, PartialEq)]
pub struct ThemeApp {
    pub app: store::App,
    pub installed: bool,
}

/// What is on the device and what is in the store.
#[derive(Debug, Default, PartialEq)]
pub struct Shelf {
    /// Those on the device first.
    pub themes: Vec<Entry>,
    pub icons: Vec<Icons>,
    /// Every file behind them.
    pub files: Vec<File>,
    pub waiting: Vec<Waiting>,
    pub apps: Vec<ThemeApp>,
    /// Ids the store offers, newest first.
    pub offered: Vec<String>,
    /// Editor's choices.
    pub featured: Vec<String>,
}

impl Shelf {
    fn new(offer: &Offer) -> Self {
        let mut files = catalogue::installed(Path::new(SAVED), Path::new(APPS));
        let folders = SHARED.map(Path::new);
        let waiting = catalogue::waiting(&folders, &files);
        for file in &offer.files {
            if !files.iter().any(|held| held.id == file.id) {
                files.push(file.clone());
            }
        }
        let (themes, icons) = catalogue::shelve(&files);
        let installed = |id: &str| Path::new(APPS).join(id).is_dir();
        let apps = offer.apps.iter().map(|app| ThemeApp {
            app: app.clone(),
            installed: installed(&app.id),
        });
        Self {
            themes,
            icons,
            waiting,
            apps: apps.collect(),
            offered: offer.files.iter().map(|f| f.id.clone()).collect(),
            featured: offer.featured.clone(),
            files,
        }
    }

    pub fn theme(&self, id: &str) -> Option<&Entry> {
        self.themes.iter().find(|entry| entry.id == id)
    }

    fn file(&self, id: &str) -> Option<&File> {
        self.files.iter().find(|file| file.id == id)
    }

    /// Where what `what` names comes from.
    pub fn source(&self, what: &What) -> Option<&Source> {
        match what {
            What::Theme(id) => self.theme(id).map(|e| &e.source),
            What::Icons(pack) => self
                .icons
                .iter()
                .find(|i| i.pack == *pack)
                .map(|i| &i.source),
            _ => None,
        }
    }

    /// What `what` would make of the theme in force, keeping what helps the eyes.
    pub fn look(&self, what: &What, now: Theme) -> Option<Theme> {
        let eased = |look: Theme| {
            look.with_large_text(now.large_text())
                .with_contrast(now.contrast)
        };
        Some(match what {
            What::Theme(id) => eased(self.theme(id)?.look),
            What::Wallpaper(id) => {
                let from = self.theme(id)?.look;
                eased(
                    from.with_style(now.style)
                        .with_pack(now.pack)
                        .with_font(now.font),
                )
            }
            What::Icons(pack) => now.with_pack(*pack),
            What::Font(face) => now.with_font(*face),
            What::Home(style) => now.with_style(*style),
        })
    }
}

/// What a thread came back with.
enum Answer {
    Offer(Result<Offer, String>),
    Package(String, Result<Vec<u8>, String>),
}

#[derive(Clone, Default)]
pub struct Themes {
    pub now: Option<Theme>,
    pub tab: Tab,
    pub filter: Filter,
    pub mine: bool,
    pub query: String,
    pub open: Option<What>,
    pub shelf: Arc<Shelf>,
    pub reach: Reach,
    pub pictures: Pictures,
    /// Something to be told, and the theme app it asks about removing.
    pub notice: Option<(String, Option<String>)>,
    /// The theme app being downloaded.
    pub fetching: Option<String>,
    /// [`Pictures::turn`] as last seen, so that new pictures are put on screen.
    turn: u32,
    offer: Arc<Offer>,
    answers: Arc<Mutex<Vec<Answer>>>,
}

impl PartialEq for Themes {
    fn eq(&self, other: &Self) -> bool {
        self.now == other.now
            && (self.tab, self.filter, self.mine) == (other.tab, other.filter, other.mine)
            && self.query == other.query
            && self.open == other.open
            && self.shelf == other.shelf
            && self.reach == other.reach
            && self.notice == other.notice
            && self.fetching == other.fetching
            && self.turn == other.turn
    }
}

fn store_address() -> Option<String> {
    rd_service::connect(config::NAME)
        .and_then(|mut c| Ok(c.invoke::<config::Get>(&STORE.into())?))
        .ok()
        .flatten()
}

/// Has the package service install what was downloaded.
fn install(id: &str, package: &[u8]) -> Result<(), String> {
    // A file it can be handed, in a folder only this service writes to.
    let path = Path::new(SAVED).join(format!("{id}.part"));
    let done = (|| {
        std::fs::File::create(&path)
            .and_then(|mut file| file.write_all(package))
            .map_err(|e| e.to_string())?;
        let file = std::fs::File::open(&path).map_err(|e| e.to_string())?;
        let mut service = rd_service::connect(packages::NAME).map_err(|e| e.to_string())?;
        service
            .invoke_with_files::<packages::Install>(&(), &[file.as_fd()])
            .map_err(|e| e.to_string())
    })();
    let _ = std::fs::remove_file(path);
    done.map(|_| ())
}

impl Themes {
    pub fn now(&self) -> Theme {
        self.now.unwrap_or(theme::DARK)
    }

    fn read_theme(&mut self) {
        if let Ok(now) = theme::current() {
            self.now = Some(now);
        }
    }

    fn stock(&mut self) {
        self.shelf = Arc::new(Shelf::new(&self.offer));
    }

    /// Runs `work` without holding up the screen.
    fn later(&self, work: impl FnOnce() -> Answer + Send + 'static) {
        let answers = self.answers.clone();
        std::thread::spawn(move || {
            let answer = work();
            if let Ok(mut answers) = answers.lock() {
                answers.push(answer);
            }
        });
    }

    /// Asks the store what it has.
    fn ask(&mut self) {
        if self.reach == Reach::Asking {
            return;
        }
        let Some(server) = store_address() else {
            self.reach = Reach::None;
            return;
        };
        self.reach = Reach::Asking;
        self.later(move || Answer::Offer(store::offer(&server)));
    }

    fn hear(&mut self) {
        let heard = match self.answers.lock() {
            Ok(mut answers) => std::mem::take(&mut *answers),
            Err(_) => return,
        };
        for answer in heard {
            match answer {
                Answer::Offer(Ok(offer)) => {
                    println!("[THEMES] store offers {}", offer.files.len());
                    self.offer = Arc::new(offer);
                    self.reach = Reach::Reached;
                    self.stock();
                }
                Answer::Offer(Err(why)) => {
                    println!("[THEMES] cannot reach the store: {why}");
                    self.reach = Reach::Failed;
                }
                Answer::Package(id, fetched) => {
                    self.fetching = None;
                    match fetched.and_then(|package| install(&id, &package)) {
                        Ok(()) => println!("[THEMES] installed app {id}"),
                        Err(why) => self.tell(format!("Cannot install: {why}")),
                    }
                    self.stock();
                }
            }
        }
    }

    fn tell(&mut self, what: String) {
        println!("[THEMES] told: {what}");
        self.notice = Some((what, None));
    }

    fn apply(&mut self, look: Theme) {
        match theme::choose(look) {
            Ok(()) => {
                self.now = Some(look);
                println!("[THEMES] appearance = {}", look.value());
            }
            Err(error) => self.tell(format!("Cannot apply: {error}")),
        }
    }

    fn keep(&mut self, id: &str, text: &str, done: &str) {
        match store::save(Path::new(SAVED), id, text) {
            Ok(()) => println!("[THEMES] {done} {id}"),
            Err(error) => self.tell(format!("Cannot keep it: {error}")),
        }
    }

    /// The file behind what is open: a theme's or a pack's.
    fn opened(&self) -> Option<String> {
        match &self.open {
            Some(What::Theme(id)) => Some(id.clone()),
            Some(What::Icons(pack)) => Some(pack.name().to_owned()),
            _ => None,
        }
    }

    /// Keeps the file that is open, with the icons it needs.
    fn download(&mut self) {
        let Some(id) = self.opened() else {
            return;
        };
        let shelf = self.shelf.clone();
        let needs = match &self.open {
            Some(What::Theme(id)) => shelf.theme(id).map(|e| e.look.pack.name()),
            _ => None,
        };
        for id in needs.filter(|&pack| pack != id).into_iter().chain([&*id]) {
            if let Some(file) = shelf.file(id)
                && file.source == Source::Store
            {
                self.keep(id, &file.text, "downloaded");
            }
        }
        self.stock();
    }
}

impl App for Themes {
    type Msg = Message;

    fn page(&self) -> Page<Message> {
        page::page(self)
    }

    fn start(&mut self, _device: &mut Device) {
        self.read_theme();
        self.stock();
        self.ask();
    }

    fn update(&mut self, message: Message, _device: &mut Device) {
        match message {
            Message::Tab(tab) => {
                self.tab = tab;
                self.query.clear();
                println!("[THEMES] tab = {tab:?}");
            }
            Message::Filter(filter) => {
                println!("[THEMES] filter = {filter:?}");
                self.filter = filter;
                self.tab = Tab::Themes;
            }
            Message::Mine(mine) => {
                self.mine = mine;
                if mine {
                    self.stock();
                    println!("[THEMES] mine: {} to import", self.shelf.waiting.len());
                }
            }
            Message::Search(query) => self.query = query,
            Message::Open(what) => {
                if let Some(look) = self.shelf.look(&what, self.now()) {
                    println!("[THEMES] preview = {}", look.value());
                    self.open = Some(what);
                }
            }
            Message::Close => {
                self.open = None;
                println!("[THEMES] preview closed");
            }
            Message::Apply => {
                let look = self
                    .open
                    .as_ref()
                    .and_then(|what| self.shelf.look(what, self.now()));
                if let Some(look) = look {
                    self.apply(look);
                }
            }
            Message::Download => self.download(),
            Message::Remove => {
                let Some(id) = self.opened() else {
                    return;
                };
                match store::remove(Path::new(SAVED), &id) {
                    Ok(()) => println!("[THEMES] removed {id}"),
                    Err(error) => self.tell(format!("Cannot remove it: {error}")),
                }
                self.stock();
                let gone = self.open.as_ref().and_then(|w| self.shelf.source(w));
                if gone.is_none() {
                    self.open = None;
                }
            }
            Message::Import(id) => {
                let shelf = self.shelf.clone();
                let Some(found) = shelf.waiting.iter().find(|w| w.id == id) else {
                    return;
                };
                match &found.checked {
                    Ok(file) => {
                        self.keep(&id, &file.text, "imported");
                        self.stock();
                    }
                    Err(why) => self.tell(format!("Cannot install {id}: {why}")),
                }
            }
            Message::Install(id) => {
                let Some(server) = store_address() else {
                    return;
                };
                if self.fetching.is_none() {
                    self.fetching = Some(id.clone());
                    self.later(move || {
                        let fetched = store::package(&server, &id);
                        Answer::Package(id, fetched)
                    });
                }
            }
            Message::AskUninstall(id) => {
                self.notice = Some(("Remove this theme app?".into(), Some(id)));
            }
            Message::Uninstall(id) => {
                self.notice = None;
                let removed = rd_service::connect(packages::NAME)
                    .and_then(|mut c| Ok(c.invoke::<packages::Remove>(&id)?));
                match removed {
                    Ok(()) => println!("[THEMES] removed app {id}"),
                    Err(error) => self.tell(format!("Cannot remove it: {error}")),
                }
                self.stock();
            }
            Message::Dismiss => self.notice = None,
            Message::Retry => self.ask(),
            Message::Light(light) => {
                let look = self.now().with_light(light);
                self.apply(look);
            }
        }
    }

    /// The store may have answered, and the theme may have been changed elsewhere.
    fn tick(&mut self, _device: &mut Device) {
        self.read_theme();
        self.hear();
        if self.pictures.bare() {
            self.pictures.read();
        }
        self.turn = self.pictures.turn();
    }

    fn every(&self) -> Option<Duration> {
        (self.reach == Reach::Asking || self.fetching.is_some())
            .then_some(Duration::from_millis(200))
    }

    fn visibility(&mut self, visible: bool, _device: &mut Device) {
        if visible {
            // What may have been installed or copied since is picked up.
            self.pictures.read();
            self.turn = self.pictures.turn();
            self.stock();
            self.ask();
        } else {
            // Left, it opens at the store next time.
            self.open = None;
            self.notice = None;
            self.query.clear();
        }
        let state = if visible { "opened" } else { "closed" };
        println!("[THEMES] {state}");
    }
}

/// Whether a theme shows under `filter` when `query` is searched for.
pub fn shown(entry: &Entry, offered: &[String], filter: Filter, query: &str) -> bool {
    let kept = match filter {
        Filter::All => true,
        Filter::New => offered.contains(&entry.id) && entry.source != Source::Built,
        Filter::Dark => !entry.look.is_light(),
        Filter::Light => entry.look.is_light(),
    };
    kept && entry.name.to_lowercase().contains(&query.to_lowercase())
}
