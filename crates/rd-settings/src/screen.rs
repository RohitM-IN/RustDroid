//! The window and the page on it: moving between pages, drawing, and doing what a row says.

use rd_interfaces::window::Placement;
use rd_interfaces::{apps, config};
use rd_sdk::design::{Cache, Hit, Layout};
use rd_service::Error;
use rd_settings::search::Index;
use rd_settings::sections::{self, ROOT};
use rd_settings::view::{BACK, Block, Drawn, Frame, Placed, Typed, block_at, layout, view_height};
use rd_settings_kit::{Action, Outcome, Panel};
use rd_ui::theme::Theme;
use rd_ui::{Canvas, Fonts, Rect, Window, screen_size};

/// What is showing: a page of a section, or the search page.
enum Page {
    Panel(Box<dyn Panel>),
    Search(Index),
}

impl Page {
    fn title(&self) -> String {
        match self {
            Self::Panel(panel) => panel.title(),
            Self::Search(_) => "Search".into(),
        }
    }
}

/// A page written with the design system; its messages are what to do, `None` going back.
type Designed = rd_sdk::design::Page<Option<Action>>;

fn lay(page: &Designed, scroll: u32) -> Layout<'_, Option<Action>> {
    Layout::new(
        page,
        Rect::new(0, 0, screen_size().0, view_height()),
        scroll,
        0,
    )
}

/// A section's failure, as this program reports failures.
fn failed(error: rd_settings_kit::Error) -> Error {
    Error::from(std::io::Error::other(error.to_string()))
}

fn open(route: &str) -> Result<Page, Error> {
    let found = sections::open(route).or_else(|| sections::open(ROOT));
    let mut panel = found.ok_or_else(|| failed("there is no home page".into()))?;
    panel.load().map_err(failed)?;
    Ok(Page::Panel(panel))
}

const LONGEST_QUERY: usize = 24;
/// As long as a Wi-Fi password may be.
const LONGEST_PASSWORD: usize = 63;

pub struct Screen {
    fonts: Fonts,
    pub window: Window,
    canvas: Canvas,
    drawn: Drawn,
    theme: Theme,
    /// The page showing, if it is written with the design system.
    designed: Option<Designed>,
    pictures: Cache,
    /// The pages gone through to get here, each with how far it was scrolled. The last is
    /// showing; the first is always the home page.
    path: Vec<(Page, u32)>,
    placed: Vec<Placed>,
    title: String,
    query: String,
    /// A dot for each character of a password.
    masked: String,
    /// How far down the list is.
    pub scroll: u32,
    /// The block lit up under a finger.
    pub pressed: Option<usize>,
}

/// Everything about the screen that a picture is drawn from. A macro rather than a method, so
/// that only these fields are borrowed and the canvas can be drawn on meanwhile.
macro_rules! frame {
    ($screen:ident) => {{
        let hint = $screen.hint();
        let shown = if $screen.prompting() {
            $screen.masked.as_str()
        } else {
            $screen.query.as_str()
        };
        Frame {
            placed: &$screen.placed,
            scroll: $screen.scroll,
            pressed: $screen.pressed,
            title: &$screen.title,
            back: $screen.path.len() > 1,
            query: hint.map(|hint| (shown, hint)),
        }
    }};
}

impl Screen {
    pub fn open() -> Result<Self, Box<dyn std::error::Error>> {
        let mut screen = Self {
            fonts: Fonts::load()?,
            window: Window::open(Placement {
                x: 0,
                y: 0,
                width: screen_size().0,
                height: view_height(),
            })?,
            canvas: Canvas::new(screen_size().0, view_height()),
            drawn: Drawn::default(),
            theme: rd_ui::theme::DARK,
            designed: None,
            pictures: Cache::default(),
            path: Vec::new(),
            placed: Vec::new(),
            title: String::new(),
            query: String::new(),
            masked: String::new(),
            scroll: 0,
            pressed: None,
        };
        // Drawn before it is first opened, so that opening shows it at once.
        screen.reset()?;
        Ok(screen)
    }

    fn searching(&self) -> bool {
        matches!(self.path.last(), Some((Page::Search(_), _)))
    }

    /// What the box in the bar says before anything is typed, if this page has one.
    fn hint(&self) -> Option<&'static str> {
        match self.path.last() {
            Some((Page::Search(_), _)) => Some("Search settings"),
            Some((Page::Panel(panel), _)) => panel.prompt(),
            None => None,
        }
    }

    fn prompting(&self) -> bool {
        !self.searching() && self.hint().is_some()
    }

    /// Whether the keyboard is wanted.
    pub fn typing(&self) -> bool {
        self.hint().is_some()
    }

    /// How far the list can be scrolled.
    pub fn most(&self) -> u32 {
        match &self.designed {
            Some(page) => lay(page, self.scroll).most(),
            None => frame!(self).most(),
        }
    }

    /// Reads the page's data again and draws it, as it may have changed.
    pub fn refresh(&mut self) -> Result<(), Error> {
        if let Some((Page::Panel(panel), _)) = self.path.last_mut() {
            panel.load().map_err(failed)?;
        }
        self.arrange()
    }

    /// Lays the page out again, after it or what it shows has changed.
    fn arrange(&mut self) -> Result<(), Error> {
        self.theme = rd_ui::theme::current()?;
        let home = self.path.len() == 1;
        let Some((page, _)) = self.path.last() else {
            return Ok(());
        };
        self.title = page.title();
        self.designed = match page {
            Page::Panel(panel) => panel.designed(),
            Page::Search(_) => None,
        };
        self.placed = match page {
            Page::Search(index) => layout(None, false, index.find(&self.query)),
            Page::Panel(panel) => layout(Some(&self.title), home, panel.sections()),
        };
        self.scroll = self.scroll.min(self.most());
        self.pressed = None;
        self.show()
    }

    /// Draws what has changed: blocks drawn before are only copied.
    pub fn show(&mut self) -> Result<(), Error> {
        let theme = self.theme;
        if let Some(page) = &self.designed {
            let mut screen = rd_sdk::Screen {
                canvas: &mut self.canvas,
                fonts: &self.fonts,
                theme,
            };
            lay(page, self.scroll).draw(&mut screen, None, &mut self.pictures);
        } else {
            let frame = frame!(self);
            frame.draw(&mut self.canvas, &self.fonts, theme, &mut self.drawn);
        }
        self.window.show(&self.canvas)?;
        let typing = self.typing();
        self.window.typing(typing)
    }

    pub fn scroll_to(&mut self, to: u32) -> Result<(), Error> {
        if to != self.scroll {
            self.scroll = to;
            self.show()?;
        }
        Ok(())
    }

    /// Puts a page on top of this one.
    fn push(&mut self, page: Page) -> Result<(), Error> {
        println!("[SETTINGS] page: {}", page.title());
        // Remembered for coming back.
        if let Some((_, scroll)) = self.path.last_mut() {
            *scroll = self.scroll;
        }
        self.path.push((page, 0));
        if self.prompting() {
            self.clear_typed();
        }
        self.scroll = 0;
        self.arrange()
    }

    fn search(&mut self) -> Result<(), Error> {
        self.query.clear();
        self.push(Page::Search(Index::build(ROOT, sections::open)))
    }

    fn back(&mut self) -> Result<(), Error> {
        // A password is not left for another page to show.
        if self.prompting() {
            self.clear_typed();
        }
        // The page left is dropped, with everything it read.
        self.path.pop();
        self.scroll = self.path.last().map_or(0, |(_, scroll)| *scroll);
        self.refresh()?;
        println!("[SETTINGS] page: {}", self.title);
        Ok(())
    }

    /// Goes to the page something else asked for, if anything did, when shown.
    pub fn follow(&mut self) -> Result<(), Error> {
        let mut config = rd_service::connect(config::NAME)?;
        let key = config::SETTINGS_ROUTE.to_owned();
        let asked = config.invoke::<config::Get>(&key)?;
        let Some(route) = asked.filter(|route| !route.is_empty()) else {
            return Ok(());
        };
        config.invoke::<config::Set>(&(key, String::new()))?;
        self.reset()?;
        let page = open(&route)?;
        self.push(page)
    }

    /// The page before this one, or home from the first.
    pub fn go_back(&mut self) -> Result<(), Error> {
        if self.path.len() > 1 {
            return self.back();
        }
        rd_service::connect(apps::NAME)?.invoke::<apps::Home>(&())?;
        Ok(())
    }

    /// Returns to the home page, which is what opening shows.
    pub fn reset(&mut self) -> Result<(), Error> {
        self.path.clear();
        self.path.push((open(ROOT)?, 0));
        self.clear_typed();
        self.scroll = 0;
        self.arrange()
    }

    fn clear_typed(&mut self) {
        self.query.clear();
        self.masked.clear();
    }

    /// Gives a page what was typed for it.
    fn enter(&mut self) -> Result<(), Error> {
        let Some((Page::Panel(panel), _)) = self.path.last_mut() else {
            return Ok(());
        };
        match panel.enter(&self.query).map_err(failed)? {
            Outcome::Stay => self.refresh(),
            Outcome::Leave => self.back(),
        }
    }

    /// Types on the search page, or into a page's password box.
    pub fn key(&mut self, typed: Typed) -> Result<(), Error> {
        let secret = self.prompting();
        let longest = if secret {
            LONGEST_PASSWORD
        } else {
            LONGEST_QUERY
        };
        match typed {
            Typed::Delete => {
                self.query.pop();
            }
            // Chooses what was searched for: the first found.
            Typed::Enter if secret => return self.enter(),
            Typed::Enter => {
                let first = self.placed.iter().find_map(|placed| match &placed.block {
                    Block::Row { row, .. } => row.action.clone(),
                    _ => None,
                });
                return match first {
                    Some(action) if !self.query.is_empty() => self.act(action),
                    _ => Ok(()),
                };
            }
            Typed::Char(_) if self.query.chars().count() >= longest => return Ok(()),
            Typed::Char(c) => self.query.push(c),
            // A password is never put on the clipboard.
            Typed::Copy if secret => return Ok(()),
            Typed::Copy => {
                self.window.copy(&self.query);
                return Ok(());
            }
            Typed::Paste => {
                let text = self.window.paste().unwrap_or_default();
                let mut typed = rd_ui::keyboard::pasted(&text, false);
                return typed.try_for_each(|typed| self.key(typed));
            }
        }
        self.masked = "\u{2022}".repeat(self.query.chars().count());
        self.scroll = 0;
        self.arrange()?;
        if secret {
            return Ok(());
        }
        let results = self.placed.len();
        println!("[SETTINGS] search: {} ({results})", self.query);
        Ok(())
    }

    /// Does what choosing a row says.
    fn act(&mut self, action: Action) -> Result<(), Error> {
        match action {
            Action::Open(route) => {
                let page = open(&route)?;
                self.push(page)
            }
            Action::Do(command) => {
                let Some((Page::Panel(panel), _)) = self.path.last_mut() else {
                    return Ok(());
                };
                match panel.act(&command).map_err(failed)? {
                    Outcome::Stay => self.refresh(),
                    Outcome::Leave => self.back(),
                }
            }
        }
    }

    pub fn tap(&mut self, x: i32, y: i32) -> Result<(), Error> {
        if let Some(page) = &self.designed {
            return match lay(page, self.scroll).tapped(x, y) {
                Some(Hit::Message(Some(action))) => self.act(action),
                Some(Hit::Message(None)) => self.back(),
                Some(Hit::Focus(_)) | None => Ok(()),
            };
        }
        if self.path.len() > 1 && BACK.contains(x, y) {
            return self.back();
        }
        match self.block_under(x, y).map(|i| self.placed[i].block.clone()) {
            Some(Block::SearchBar) => self.search(),
            Some(Block::Row { row, .. }) => row.action.map_or(Ok(()), |a| self.act(a)),
            _ => Ok(()),
        }
    }

    fn block_under(&self, x: i32, y: i32) -> Option<usize> {
        let bottom = frame!(self).bottom();
        block_at(&self.placed, x, y, self.scroll, bottom)
    }

    /// What lights up under a finger: only what does something when chosen.
    pub fn touched(&self, x: i32, y: i32) -> Option<usize> {
        if self.designed.is_some() {
            return None;
        }
        self.block_under(x, y)
            .filter(|&i| match &self.placed[i].block {
                Block::SearchBar => true,
                Block::Row { row, .. } => row.action.is_some(),
                _ => false,
            })
    }
}
