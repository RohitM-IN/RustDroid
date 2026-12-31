//! What the store knows and what choosing does.

use crate::art::Pictures;
use crate::catalogue::{self, Entry, Source};
use crate::page;
use crate::store::{self, Offer};
use rd_interfaces::config;
use rd_sdk::Device;
use rd_sdk::design::{App, Page};
use rd_ui::Typeface;
use rd_ui::icons::Pack;
use rd_ui::theme::{self, HomeStyle, Theme};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The service's own folder, where downloaded themes are kept.
const SAVED: &str = "/data/rd-themes";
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

/// The themes on the device and those in the store.
#[derive(Debug, Default, PartialEq)]
pub struct Shelf {
    /// Those on the device first.
    pub themes: Vec<Entry>,
    /// Ids the store offers, newest first.
    pub offered: Vec<String>,
    /// Editor's choices.
    pub featured: Vec<String>,
}

impl Shelf {
    fn new(saved: &Path, offer: &Offer) -> Self {
        let mut themes = catalogue::installed(saved);
        for entry in &offer.themes {
            if !themes.iter().any(|t| t.id == entry.id) {
                themes.push(entry.clone());
            }
        }
        Self {
            themes,
            offered: offer.themes.iter().map(|t| t.id.clone()).collect(),
            featured: offer.featured.clone(),
        }
    }

    pub fn theme(&self, id: &str) -> Option<&Entry> {
        self.themes.iter().find(|entry| entry.id == id)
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
                let mut look = from.with_style(now.style);
                look.pack = now.pack;
                look.font = now.font;
                eased(look)
            }
            What::Icons(pack) => {
                let mut look = now;
                look.pack = *pack;
                look
            }
            What::Font(face) => now.with_font(*face),
            What::Home(style) => now.with_style(*style),
        })
    }
}

type Answer = Arc<Mutex<Option<Result<Offer, String>>>>;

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
    /// [`Pictures::turn`] as last seen, so that new pictures are put on screen.
    turn: u32,
    offer: Arc<Offer>,
    answer: Answer,
}

impl PartialEq for Themes {
    fn eq(&self, other: &Self) -> bool {
        self.now == other.now
            && (self.tab, self.filter, self.mine) == (other.tab, other.filter, other.mine)
            && self.query == other.query
            && self.open == other.open
            && self.shelf == other.shelf
            && self.reach == other.reach
            && self.turn == other.turn
    }
}

fn store_address() -> Option<String> {
    rd_service::connect(config::NAME)
        .and_then(|mut c| Ok(c.invoke::<config::Get>(&STORE.into())?))
        .ok()
        .flatten()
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
        self.shelf = Arc::new(Shelf::new(Path::new(SAVED), &self.offer));
    }

    /// Asks the store what it has, without holding up the screen.
    fn ask(&mut self) {
        if self.reach == Reach::Asking {
            return;
        }
        let Some(server) = store_address() else {
            self.reach = Reach::None;
            return;
        };
        self.reach = Reach::Asking;
        let answer = self.answer.clone();
        std::thread::spawn(move || {
            let offer = store::offer(&server);
            if let Ok(mut answer) = answer.lock() {
                *answer = Some(offer);
            }
        });
    }

    fn hear(&mut self) {
        let Some(answer) = self.answer.lock().ok().and_then(|mut a| a.take()) else {
            return;
        };
        match answer {
            Ok(offer) => {
                println!("[THEMES] store offers {}", offer.themes.len());
                self.offer = Arc::new(offer);
                self.reach = Reach::Reached;
                self.stock();
            }
            Err(why) => {
                println!("[THEMES] cannot reach the store: {why}");
                self.reach = Reach::Failed;
            }
        }
    }

    fn apply(&mut self, look: Theme) {
        match theme::choose(look) {
            Ok(()) => {
                self.now = Some(look);
                println!("[THEMES] appearance = {}", look.value());
            }
            Err(error) => println!("[THEMES] cannot apply: {error}"),
        }
    }

    /// The theme open, if it is one.
    fn opened(&self) -> Option<&Entry> {
        match &self.open {
            Some(What::Theme(id)) => self.shelf.theme(id),
            _ => None,
        }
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
            Message::Mine(mine) => self.mine = mine,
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
            Message::Download => {
                if let Some(entry) = self.opened() {
                    match store::save(Path::new(SAVED), entry) {
                        Ok(()) => println!("[THEMES] downloaded {}", entry.id),
                        Err(error) => println!("[THEMES] cannot keep {}: {error}", entry.id),
                    }
                    self.stock();
                }
            }
            Message::Remove => {
                let Some(id) = self.opened().map(|entry| entry.id.clone()) else {
                    return;
                };
                match store::remove(Path::new(SAVED), &id) {
                    Ok(()) => println!("[THEMES] removed {id}"),
                    Err(error) => println!("[THEMES] cannot remove {id}: {error}"),
                }
                self.stock();
                if self.shelf.theme(&id).is_none() {
                    self.open = None;
                }
            }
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
        (self.reach == Reach::Asking).then_some(Duration::from_millis(200))
    }

    fn visibility(&mut self, visible: bool, _device: &mut Device) {
        if visible {
            // What may have been installed since is picked up.
            self.pictures.read();
            self.turn = self.pictures.turn();
            self.ask();
        } else {
            // Left, it opens at the store next time.
            self.open = None;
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
