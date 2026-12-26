//! The window and the page on it: moving between pages, drawing, and doing what a row says.

use rd_interfaces::window::Placement;
use rd_interfaces::{apps, config};
use rd_service::Error;
use rd_settings::search::Index;
use rd_settings::sections::{self, ROOT};
use rd_settings::view::{
    BACK, Block, Drawn, Frame, HEIGHT, KEYBOARD, Keyboard, Placed, Typed, block_at, layout,
};
use rd_settings_kit::{Action, Outcome, Panel};
use rd_ui::theme::Theme;
use rd_ui::{Canvas, Fonts, SCREEN, Window};
use std::time::Instant;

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

pub struct Screen {
    fonts: Fonts,
    pub window: Window,
    canvas: Canvas,
    drawn: Drawn,
    theme: Theme,
    /// The pages gone through to get here, each with how far it was scrolled. The last is
    /// showing; the first is always the home page.
    path: Vec<(Page, u32)>,
    placed: Vec<Placed>,
    title: String,
    query: String,
    keyboard: Keyboard,
    /// How far down the list is.
    pub scroll: u32,
    /// The block lit up under a finger.
    pub pressed: Option<usize>,
}

/// Everything about the screen that a picture is drawn from. A macro rather than a method, so
/// that only these fields are borrowed and the canvas can be drawn on meanwhile.
macro_rules! frame {
    ($screen:ident) => {{
        let searching = $screen.searching();
        Frame {
            placed: &$screen.placed,
            scroll: $screen.scroll,
            pressed: $screen.pressed,
            title: &$screen.title,
            back: $screen.path.len() > 1,
            query: searching.then_some($screen.query.as_str()),
            keyboard: &$screen.keyboard,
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
                width: SCREEN.0,
                height: HEIGHT,
            })?,
            canvas: Canvas::new(SCREEN.0, HEIGHT),
            drawn: Drawn::default(),
            theme: rd_ui::theme::DARK,
            path: Vec::new(),
            placed: Vec::new(),
            title: String::new(),
            query: String::new(),
            keyboard: Keyboard::default(),
            scroll: 0,
            pressed: None,
        };
        // Drawn before it is first opened, so that opening shows it at once.
        screen.reset()?;
        Ok(screen)
    }

    pub fn searching(&self) -> bool {
        matches!(self.path.last(), Some((Page::Search(_), _)))
    }

    /// How far the list can be scrolled.
    pub fn most(&self) -> u32 {
        frame!(self).most()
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
        let frame = frame!(self);
        frame.draw(&mut self.canvas, &self.fonts, theme, &mut self.drawn);
        self.window.show(&self.canvas)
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
        self.scroll = 0;
        self.arrange()
    }

    fn search(&mut self) -> Result<(), Error> {
        self.query.clear();
        self.keyboard = Keyboard::default();
        self.push(Page::Search(Index::build(ROOT, sections::open)))
    }

    fn back(&mut self) -> Result<(), Error> {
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
        self.query.clear();
        self.keyboard = Keyboard::default();
        self.scroll = 0;
        self.arrange()
    }

    /// Types on the search page.
    pub fn key(&mut self, typed: Typed) -> Result<(), Error> {
        match typed {
            Typed::Delete => {
                self.query.pop();
            }
            // Chooses what was searched for: the first found.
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
            Typed::Char(_) if self.query.chars().count() >= LONGEST_QUERY => return Ok(()),
            Typed::Char(c) => self.query.push(c),
        }
        self.scroll = 0;
        self.arrange()?;
        let results = self.placed.len();
        println!("[SETTINGS] search: {} ({results})", self.query);
        Ok(())
    }

    /// A finger landed. True if it is on the keyboard, which then has it until it lifts.
    pub fn press_key(&mut self, x: i32, y: i32) -> Result<bool, Error> {
        if !self.searching() || y < KEYBOARD as i32 {
            return Ok(false);
        }
        if let Some(typed) = self.keyboard.press(KEYBOARD, x, y, Instant::now()) {
            self.key(typed)?;
        }
        self.show()?;
        Ok(true)
    }

    /// A finger lifted. True if it was the keyboard's.
    pub fn release_key(&mut self) -> Result<bool, Error> {
        if !self.keyboard.touched() {
            return Ok(false);
        }
        self.keyboard.release();
        self.show()?;
        Ok(true)
    }

    /// Whether a key is being held, to type again.
    pub fn repeating(&self) -> bool {
        self.keyboard.repeating()
    }

    pub fn repeat(&mut self) -> Result<(), Error> {
        match self.keyboard.repeat(Instant::now()) {
            Some(typed) => self.key(typed),
            None => Ok(()),
        }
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
        self.block_under(x, y)
            .filter(|&i| match &self.placed[i].block {
                Block::SearchBar => true,
                Block::Row { row, .. } => row.action.is_some(),
                _ => false,
            })
    }
}
