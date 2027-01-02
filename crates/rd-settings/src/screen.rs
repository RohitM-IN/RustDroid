//! The window and the page on it: moving between pages, drawing, and doing what a row says.

use rd_interfaces::window::Keys;
use rd_interfaces::window::{Placement, bar_height};
use rd_interfaces::{apps, config};
use rd_sdk::design::type_at;
use rd_sdk::design::{self, Cache, Hit, Layout, Ruler};
use rd_service::Error;
use rd_settings::search::Index;
use rd_settings::sections::{self, ROOT};
use rd_settings::view::{Msg, Shown};
use rd_settings_kit::{Action, Outcome, Panel};
use rd_ui::keyboard::Typed;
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

fn lay<'a>(
    page: &'a design::Page<Msg>,
    fonts: &Fonts,
    theme: Theme,
    scroll: u32,
    typing: bool,
) -> Layout<'a, Msg> {
    let (width, height) = screen_size();
    let area = Rect::new(0, 0, width, height - bar_height());
    let keyboard = if typing { rd_ui::keyboard::height() } else { 0 };
    let ruler = Ruler {
        fonts,
        look: theme.look,
    };
    Layout::new(page, &ruler, area, scroll, keyboard)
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
/// As long as the name of a host may be.
const LONGEST_TYPED: usize = 253;

/// How many pictures a page takes to give way to another, and a ripple to spread.
const FRAMES: u32 = 12;

/// The page being left, while the next one comes in.
struct Turn {
    left: Canvas,
    /// Pictures made so far.
    drawn: u32,
    back: bool,
}

impl Turn {
    /// How far it has got, of 1000: quickly at first, slowing into place.
    fn so_far(&self) -> u32 {
        let to_go = FRAMES.saturating_sub(self.drawn);
        1000 - 1000 * to_go * to_go / (FRAMES * FRAMES)
    }
}

pub struct Screen {
    fonts: Fonts,
    pub window: Window,
    canvas: Canvas,
    theme: Theme,
    /// The pages gone through to get here, each with how far it was scrolled. The last is
    /// showing; the first is always the home page.
    path: Vec<(Page, u32)>,
    /// What is showing, as the design system takes it.
    shown: design::Page<Msg>,
    pictures: Cache,
    title: String,
    query: String,
    /// Where in it the cursor was put; at the end if not.
    caret: Option<usize>,
    /// A dot for each character of a password.
    masked: String,
    /// The title of the row whose choices are down.
    dropped: Option<String>,
    /// How far down the list is.
    pub scroll: u32,
    /// The block lit up under a finger.
    pub pressed: Option<(usize, usize)>,
    /// Where the finger on it is, and how far its ripple has spread.
    finger: (i32, i32),
    spread: u32,
    turn: Option<Turn>,
}

impl Screen {
    pub fn open() -> Result<Self, Box<dyn std::error::Error>> {
        let (width, height) = screen_size();
        let height = height - bar_height();
        let mut screen = Self {
            fonts: Fonts::load()?,
            window: Window::open(Placement {
                x: 0,
                y: 0,
                width,
                height,
            })?,
            canvas: Canvas::new(width, height),
            theme: rd_ui::theme::DARK,
            path: Vec::new(),
            shown: design::Page::new(""),
            pictures: Cache::default(),
            title: String::new(),
            query: String::new(),
            caret: None,
            masked: String::new(),
            dropped: None,
            scroll: 0,
            pressed: None,
            finger: (0, 0),
            spread: 0,
            turn: None,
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

    /// Whether what is typed is hidden.
    fn secret(&self) -> bool {
        self.prompting() && matches!(self.path.last(), Some((Page::Panel(p), _)) if p.secret())
    }

    /// Whether the keyboard is wanted.
    pub fn typing(&self) -> bool {
        self.hint().is_some()
    }

    fn lay(&self) -> Layout<'_, Msg> {
        lay(
            &self.shown,
            &self.fonts,
            self.theme,
            self.scroll,
            self.typing(),
        )
    }

    /// How far the list can be scrolled.
    pub fn most(&self) -> u32 {
        self.lay().most()
    }

    /// Whether the page in front is to be read again now and then.
    pub fn live(&self) -> bool {
        matches!(self.path.last(), Some((Page::Panel(panel), _)) if panel.live())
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
        let field = self.hint().map(|hint| {
            let value = if self.secret() {
                self.masked.as_str()
            } else {
                self.query.as_str()
            };
            (value, hint)
        });
        let (searching, sections) = match page {
            Page::Search(index) => (true, index.find(&self.query)),
            Page::Panel(panel) => (false, panel.sections()),
        };
        let shown = Shown {
            title: &self.title,
            back: !home,
            search: home && !searching && !matches!(page, Page::Panel(p) if !p.searchable()),
            field,
            dropped: self.dropped.as_deref(),
        };
        self.shown = rd_settings::view::page(&shown, sections);
        self.scroll = self.scroll.min(self.most());
        self.pressed = None;
        self.show()
    }

    /// Where the cursor is in what the box shows, where a password is all dots.
    fn shown_caret(&self) -> Option<usize> {
        let caret = self.caret?;
        Some(if self.secret() {
            self.query[..caret].chars().count() * '\u{2022}'.len_utf8()
        } else {
            caret
        })
    }

    /// Puts the cursor where the box was tapped.
    fn place_cursor(&mut self, x: i32, y: i32) {
        let shown = self.shown_caret();
        let Some(at) = self.lay().cursor(shown).caret_at(&self.fonts, x, y) else {
            return;
        };
        self.caret = Some(if self.secret() {
            let before = at / '\u{2022}'.len_utf8();
            let mut places = self.query.char_indices();
            places.nth(before).map_or(self.query.len(), |(at, _)| at)
        } else {
            at
        });
    }

    /// Draws the page; blocks drawn before are only copied.
    pub fn show(&mut self) -> Result<(), Error> {
        let typing = self.typing();
        let caret = self.shown_caret();
        let mut screen = rd_sdk::Screen {
            canvas: &mut self.canvas,
            fonts: &self.fonts,
            theme: self.theme,
        };
        // The box is the first block, and always the one typed into.
        let focus = typing.then_some(0);
        let layout = lay(&self.shown, &self.fonts, self.theme, self.scroll, typing).cursor(caret);
        layout.draw(&mut screen, focus, self.pressed, &mut self.pictures);
        if let Some(pressed) = self.pressed {
            layout.ripple(
                &mut screen,
                pressed,
                self.finger,
                self.spread * 1000 / FRAMES,
            );
        }
        match &self.turn {
            Some(turn) => {
                let (width, height) = self.canvas.size();
                let mut between = Canvas::new(width, height);
                between.pass(&turn.left, &self.canvas, turn.so_far(), turn.back);
                self.window.show(&between)?;
            }
            None => self.window.show(&self.canvas)?,
        }
        let digits = matches!(self.path.last(), Some((Page::Panel(p), _)) if p.digits());
        let keys = if digits { Keys::Number } else { Keys::Text };
        self.window.typing_with(typing.then_some(keys))
    }

    /// A finger has landed: what it is on lights up, and ripples while it stays.
    pub fn press(&mut self, x: i32, y: i32) -> Result<(), Error> {
        self.pressed = self.touched(x, y);
        (self.finger, self.spread) = ((x, y), 0);
        self.show()
    }

    /// Whether anything is moving by itself.
    pub fn moving(&self) -> bool {
        self.turn.is_some() || self.pressed.is_some() && self.spread < FRAMES
    }

    /// Draws the next picture of what is moving.
    pub fn animate(&mut self) -> Result<(), Error> {
        if self.pressed.is_some() {
            self.spread = (self.spread + 1).min(FRAMES);
        }
        if let Some(turn) = &mut self.turn {
            turn.drawn += 1;
            if turn.drawn >= FRAMES {
                self.turn = None;
            }
        }
        self.show()
    }

    /// Keeps what is on screen, to be left as the next page comes in.
    fn leave(&mut self, back: bool) {
        self.turn = Some(Turn {
            left: self.canvas.clone(),
            drawn: 0,
            back,
        });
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
        self.dropped = None;
        // Remembered for coming back.
        if let Some((_, scroll)) = self.path.last_mut() {
            *scroll = self.scroll;
        }
        self.leave(false);
        self.path.push((page, 0));
        if self.prompting() {
            self.clear_typed();
        }
        self.scroll = 0;
        self.arrange()
    }

    fn search(&mut self) -> Result<(), Error> {
        self.query.clear();
        self.caret = None;
        self.push(Page::Search(Index::build(ROOT, sections::open)))
    }

    fn back(&mut self) -> Result<(), Error> {
        // A password is not left for another page to show.
        if self.prompting() {
            self.clear_typed();
        }
        self.dropped = None;
        // The page left is dropped, with everything it read.
        self.pressed = None;
        self.leave(true);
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
        // Setup stands alone: there is no way back from it into the rest.
        if route == "setup" {
            self.path.clear();
        }
        self.push(page)
    }

    /// The page before this one, or home from the first.
    pub fn go_back(&mut self) -> Result<(), Error> {
        // Back puts a drop-down away before it leaves the page.
        if self.dropped.take().is_some() {
            return self.arrange();
        }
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
        self.dropped = None;
        self.clear_typed();
        self.scroll = 0;
        self.turn = None;
        self.arrange()
    }

    fn clear_typed(&mut self) {
        self.query.clear();
        self.caret = None;
        self.masked.clear();
    }

    /// Gives a page what was typed for it.
    fn enter(&mut self) -> Result<(), Error> {
        let Some((Page::Panel(panel), _)) = self.path.last_mut() else {
            return Ok(());
        };
        let outcome = panel.enter(&self.query).map_err(failed)?;
        // A password stays, as it may want correcting; anything else is gone once entered.
        if panel.digits() || !panel.secret() || panel.prompt().is_none() {
            self.clear_typed();
        }
        match outcome {
            Outcome::Stay => self.refresh(),
            Outcome::Leave => self.back(),
        }
    }

    /// Types on the search page, or into a page's password box.
    pub fn key(&mut self, typed: Typed) -> Result<(), Error> {
        let (prompting, secret) = (self.prompting(), self.secret());
        let longest = match (prompting, secret) {
            (_, true) => LONGEST_PASSWORD,
            (true, false) => LONGEST_TYPED,
            (false, false) => LONGEST_QUERY,
        };
        match typed {
            Typed::Char(_) if self.query.chars().count() >= longest => return Ok(()),
            Typed::Char(_) | Typed::Delete => {
                let caret = self.caret.unwrap_or(self.query.len());
                let Some((query, caret)) = type_at(&self.query, caret, typed, false) else {
                    return Ok(());
                };
                (self.query, self.caret) = (query, Some(caret));
            }
            // Chooses what was searched for: the first found.
            Typed::Enter if prompting => return self.enter(),
            Typed::Enter => {
                let first = match self.path.last() {
                    Some((Page::Search(index), _)) => {
                        let mut rows = index.find(&self.query).into_iter().flat_map(|s| s.rows);
                        rows.find_map(|row| row.action)
                    }
                    _ => None,
                };
                return match first {
                    Some(action) if !self.query.is_empty() => self.act(action),
                    _ => Ok(()),
                };
            }
            // A password is never put on the clipboard.
            Typed::Copy if secret => return Ok(()),
            // There is nothing to select here, so there is nothing to cut.
            Typed::Cut => return Ok(()),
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
        if prompting {
            return Ok(());
        }
        let results = match self.path.last() {
            Some((Page::Search(index), _)) => {
                index.find(&self.query).iter().map(|s| s.rows.len()).sum()
            }
            _ => 0,
        };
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
                let outcome = panel.act(&command).map_err(failed)?;
                // A box that has just been asked for starts empty, and in sight.
                if panel.prompt().is_some() {
                    self.scroll = 0;
                    self.clear_typed();
                }
                match outcome {
                    Outcome::Stay => self.refresh(),
                    Outcome::Leave => self.back(),
                }
            }
        }
    }

    pub fn tap(&mut self, x: i32, y: i32) -> Result<(), Error> {
        match self.lay().tapped(x, y) {
            Some(Hit::Message(Msg::Act(action))) => self.act(action),
            Some(Hit::Message(Msg::Back)) => self.back(),
            Some(Hit::Message(Msg::Search)) => self.search(),
            Some(Hit::Message(Msg::Drop(title))) => {
                println!("[SETTINGS] choices: {title}");
                self.dropped = Some(title);
                self.arrange()
            }
            Some(Hit::Message(Msg::Pick(command))) => {
                self.dropped = None;
                self.act(Action::Do(command))
            }
            Some(Hit::Message(Msg::Dismiss)) => {
                self.dropped = None;
                self.arrange()
            }
            Some(Hit::Focus(_)) => {
                self.place_cursor(x, y);
                Ok(())
            }
            Some(Hit::Message(Msg::Typed) | Hit::Menu) | None => Ok(()),
        }
    }

    /// What lights up under a finger: only what does something when chosen.
    fn touched(&self, x: i32, y: i32) -> Option<(usize, usize)> {
        self.lay().touched(x, y)
    }
}
