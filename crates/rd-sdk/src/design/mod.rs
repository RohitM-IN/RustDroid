//! The design system: an application says what is on a screen, and the system decides how large
//! it is, where it goes and how it scrolls. There are no coordinates, sizes or hit testing.
//!
//! ```ignore
//! #[derive(Clone, PartialEq, Default)]
//! struct Lamp { on: bool }
//!
//! #[derive(Clone)]
//! enum Msg { Toggle }
//!
//! impl rd_sdk::design::App for Lamp {
//!     type Msg = Msg;
//!     fn page(&self) -> Page<Msg> {
//!         Page::new("Lamp").item(item("Power").switch(self.on, Msg::Toggle))
//!     }
//!     fn update(&mut self, Msg::Toggle: Msg, _device: &mut Device) {
//!         self.on = !self.on;
//!     }
//! }
//!
//! fn main() {
//!     rd_sdk::design::run(Lamp::default())
//! }
//! ```
//!
//! - Here: what a page is made of.
//! - `units`: sizes that do not depend on the screen.
//! - `layout`: where each part goes, and what a touch means.
//! - `paint`: what it looks like, through the theme's look.
//! - `host`: running an application written this way.

mod cache;
mod host;
mod layout;
mod paint;
mod units;

pub use crate::ui::{TextStyle, Tone};
pub use cache::Cache;
pub use host::{App, run};
pub use layout::{Hit, Layout};
pub use rd_ui::icons::{AppIcon, Glyph};
pub use units::Units;

use crate::Typed;

/// A button in the top bar.
#[derive(Debug, Clone)]
pub(crate) struct Action<M> {
    pub(crate) label: String,
    pub(crate) message: M,
    pub(crate) tone: Tone,
}

/// What sits at the right end of an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Accessory {
    None,
    Switch(bool),
    Check(bool),
    Radio(bool),
}

/// The picture at the left end of an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Art {
    /// A symbol in a circle of a colour, `0xRRGGBB`.
    Symbol(Glyph, u32),
    /// An application's, as the launcher shows it.
    App(AppIcon),
}

/// One row of a list.
#[derive(Debug, Clone)]
pub struct Item<M> {
    pub(crate) title: String,
    pub(crate) detail: String,
    pub(crate) accessory: Accessory,
    pub(crate) art: Option<Art>,
    pub(crate) progress: Option<u32>,
    pub(crate) tap: Option<M>,
    pub(crate) hold: Option<M>,
}

pub fn item<M>(title: impl Into<String>) -> Item<M> {
    Item {
        title: title.into(),
        detail: String::new(),
        accessory: Accessory::None,
        art: None,
        progress: None,
        tap: None,
        hold: None,
    }
}

impl<M> Item<M> {
    /// A second, quieter line.
    pub fn detail(mut self, text: impl Into<String>) -> Self {
        self.detail = text.into();
        self
    }

    pub fn tap(mut self, message: M) -> Self {
        self.tap = Some(message);
        self
    }

    pub fn hold(mut self, message: M) -> Self {
        self.hold = Some(message);
        self
    }

    /// Choosing the row gives `message`, for the application to turn it over.
    pub fn switch(mut self, on: bool, message: M) -> Self {
        self.accessory = Accessory::Switch(on);
        self.tap(message)
    }

    pub fn check(mut self, on: bool, message: M) -> Self {
        self.accessory = Accessory::Check(on);
        self.tap(message)
    }

    /// The one chosen of several.
    pub fn radio(mut self, on: bool, message: M) -> Self {
        self.accessory = Accessory::Radio(on);
        self.tap(message)
    }

    pub fn art(mut self, art: Art) -> Self {
        self.art = Some(art);
        self
    }

    /// How much of something is used, out of 1000, under the words.
    pub fn progress(mut self, done: u32) -> Self {
        self.progress = Some(done);
        self
    }
}

#[derive(Debug, Clone)]
pub(crate) enum Block<M> {
    Header(String),
    /// Room between groups.
    Gap,
    Item(Item<M>),
    Button {
        label: String,
        message: M,
        tone: Tone,
    },
    /// One line of typed text.
    Input {
        value: String,
        hint: String,
        typed: fn(Typed) -> M,
    },
    /// Lines of typed text, filling the rest of the screen.
    Editor {
        value: String,
        typed: fn(Typed) -> M,
    },
    /// A quiet line, such as how saving went.
    Note(String),
    /// Out of 1000.
    Progress(u32),
    /// Said where there is nothing to list.
    Empty {
        title: String,
        hint: String,
    },
}

/// A question over the page. Back, or a tap outside, gives its `cancel`.
#[derive(Debug, Clone)]
pub struct Dialog<M> {
    pub(crate) title: String,
    pub(crate) text: String,
    pub(crate) cancel: (String, M),
    pub(crate) confirm: (String, M, Tone),
}

pub fn dialog<M>(
    title: impl Into<String>,
    text: impl Into<String>,
    cancel: (&str, M),
    confirm: (&str, M, Tone),
) -> Dialog<M> {
    Dialog {
        title: title.into(),
        text: text.into(),
        cancel: (cancel.0.into(), cancel.1),
        confirm: (confirm.0.into(), confirm.1, confirm.2),
    }
}

/// Everything on a screen: a bar with the title, then blocks, one below another.
#[derive(Debug, Clone)]
pub struct Page<M> {
    pub(crate) title: String,
    pub(crate) back: Option<M>,
    pub(crate) actions: Vec<Action<M>>,
    pub(crate) tabs: Vec<(String, M)>,
    pub(crate) tab: usize,
    pub(crate) blocks: Vec<Block<M>>,
    pub(crate) dialog: Option<Dialog<M>>,
}

impl<M> Page<M> {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            back: None,
            actions: Vec::new(),
            tabs: Vec::new(),
            tab: 0,
            blocks: Vec::new(),
            dialog: None,
        }
    }

    /// Shows a way back, which the back gesture takes too.
    pub fn back(mut self, message: M) -> Self {
        self.back = Some(message);
        self
    }

    /// A button in the bar. There is room for two beside a back button.
    pub fn action(mut self, label: impl Into<String>, message: M) -> Self {
        self.actions.push(Action {
            label: label.into(),
            message,
            tone: Tone::Usual,
        });
        self
    }

    /// An [`Page::action`] that cannot be undone.
    pub fn danger(mut self, label: impl Into<String>, message: M) -> Self {
        self.actions.push(Action {
            label: label.into(),
            message,
            tone: Tone::Danger,
        });
        self
    }

    /// Ways of looking at the same thing, the `chosen` one marked.
    pub fn tabs<const N: usize>(mut self, chosen: usize, tabs: [(&str, M); N]) -> Self {
        self.tabs = tabs
            .into_iter()
            .map(|(label, message)| (label.into(), message))
            .collect();
        self.tab = chosen;
        self
    }

    pub fn header(mut self, text: impl Into<String>) -> Self {
        self.blocks.push(Block::Header(text.into()));
        self
    }

    /// Room between groups that have no header.
    pub fn gap(mut self) -> Self {
        self.blocks.push(Block::Gap);
        self
    }

    pub fn item(mut self, item: Item<M>) -> Self {
        self.blocks.push(Block::Item(item));
        self
    }

    pub fn items(mut self, items: impl IntoIterator<Item = Item<M>>) -> Self {
        self.blocks.extend(items.into_iter().map(Block::Item));
        self
    }

    /// Items under a header.
    pub fn section(self, header: &str, items: impl IntoIterator<Item = Item<M>>) -> Self {
        self.header(header).items(items)
    }

    pub fn button(mut self, label: impl Into<String>, message: M, tone: Tone) -> Self {
        self.blocks.push(Block::Button {
            label: label.into(),
            message,
            tone,
        });
        self
    }

    /// One line to type into. `typed` makes the message for each key.
    pub fn input(mut self, value: &str, hint: &str, typed: fn(Typed) -> M) -> Self {
        self.blocks.push(Block::Input {
            value: value.into(),
            hint: hint.into(),
            typed,
        });
        self
    }

    /// Lines to type into, filling what is left of the screen. The keyboard comes up with it.
    pub fn editor(mut self, value: &str, typed: fn(Typed) -> M) -> Self {
        self.blocks.push(Block::Editor {
            value: value.into(),
            typed,
        });
        self
    }

    /// A quiet line. Nothing is added for an empty one.
    pub fn note(mut self, text: impl Into<String>) -> Self {
        let text = text.into();
        if !text.is_empty() {
            self.blocks.push(Block::Note(text));
        }
        self
    }

    pub fn progress(mut self, done: u32) -> Self {
        self.blocks.push(Block::Progress(done));
        self
    }

    pub fn empty(mut self, title: &str, hint: &str) -> Self {
        self.blocks.push(Block::Empty {
            title: title.into(),
            hint: hint.into(),
        });
        self
    }

    pub fn dialog(mut self, dialog: Option<Dialog<M>>) -> Self {
        self.dialog = dialog;
        self
    }
}
