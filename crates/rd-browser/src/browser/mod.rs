//! What the application is doing: the screen it shows, the text being typed, and the engine.

mod events;

use crate::address;
use crate::engine::{Engine, View};
use crate::history::History;
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    /// Looking at a page.
    Page,
    /// Typing in the address.
    Typing,
    /// Choosing among the tabs.
    Tabs,
    /// The three dots' list, over the page.
    Menu,
    /// The same, over the tabs.
    TabsMenu,
}

#[derive(Clone)]
pub struct Browser {
    /// Absent until the browser is first on screen, or if it cannot start.
    pub engine: Option<Rc<RefCell<Engine>>>,
    /// Why there is no engine.
    pub failed: Option<&'static str>,
    pub view: View,
    pub mode: Mode,
    /// What has been typed in the address.
    pub typed: String,
    pub history: History,
}

/// Whether the screen would look the same: the engine itself is told of by `view`.
impl PartialEq for Browser {
    fn eq(&self, other: &Self) -> bool {
        self.engine.is_some() == other.engine.is_some()
            && self.failed == other.failed
            && self.view == other.view
            && self.mode == other.mode
            && self.typed == other.typed
            && self.history == other.history
    }
}

impl Browser {
    pub fn new() -> Self {
        Self {
            engine: None,
            failed: None,
            view: View::default(),
            mode: Mode::Page,
            typed: String::new(),
            history: History::load(),
        }
    }

    /// Whether the page in front is the browser's own start page.
    pub fn at_start(&self) -> bool {
        address::is_home(&self.view.url)
    }

    /// The engine is large, so it is only started when it is first needed.
    fn start_engine(&mut self) {
        if self.engine.is_some() {
            return;
        }
        match Engine::new() {
            Ok(engine) => self.engine = Some(Rc::new(RefCell::new(engine))),
            Err(error) => {
                println!("[BROWSER] cannot start: {error}");
                self.failed = Some("The browser could not start");
            }
        }
    }

    fn type_address(&mut self) {
        self.mode = Mode::Typing;
        self.typed.clear();
        println!("[BROWSER] typing");
    }

    /// Opens what was typed or chosen.
    fn go(&mut self, to: &str) {
        self.mode = Mode::Page;
        if let Some(engine) = &self.engine {
            engine.borrow_mut().load(address::resolve(to));
        }
    }

    fn show_tabs(&mut self) {
        if let Some(engine) = &self.engine {
            engine.borrow_mut().snapshot();
        }
        self.mode = Mode::Tabs;
        println!("[BROWSER] tab list");
    }
}
