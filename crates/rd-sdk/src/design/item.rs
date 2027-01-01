//! One row of a list.

use super::{AppIcon, Glyph, Image};

/// What sits at the right end of an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Accessory {
    None,
    Switch(bool),
    Check(bool),
    Radio(bool),
}

/// The picture at the left end of an item.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Art {
    /// A symbol in a circle of a colour, `0xRRGGBB`.
    Symbol(Glyph, u32),
    /// An application's, as the launcher shows it.
    App(AppIcon),
    /// A square of a colour with a few letters, as a file's kind.
    Tag(String, u32),
    /// A folder of a colour.
    Folder(u32),
    /// A Wi-Fi network: the arcs its signal reaches, of three, and a lock if it asks for a
    /// password.
    Wifi(u8, bool),
    Image(Image),
}

/// A row's place among those dragged into order, and what moving it gives.
pub(crate) type Movable<M> = (usize, fn(usize, usize) -> M);

/// One row of a list.
#[derive(Debug, Clone)]
pub struct Item<M> {
    pub(crate) title: String,
    pub(crate) detail: String,
    /// What the row is set to, shown at its end.
    pub(crate) value: String,
    pub(crate) accessory: Accessory,
    pub(crate) art: Option<Art>,
    pub(crate) progress: Option<u32>,
    pub(crate) selected: Option<bool>,
    /// It is the one in use, its name in the accent.
    pub(crate) marked: bool,
    pub(crate) tap: Option<M>,
    pub(crate) hold: Option<M>,
    pub(crate) enabled: bool,
    pub(crate) dismiss: Option<M>,
    /// Its place among rows that are dragged into order, and what moving it gives.
    pub(crate) movable: Option<Movable<M>>,
}

pub fn item<M>(title: impl Into<String>) -> Item<M> {
    Item {
        title: title.into(),
        detail: String::new(),
        value: String::new(),
        accessory: Accessory::None,
        art: None,
        progress: None,
        selected: None,
        marked: false,
        tap: None,
        hold: None,
        enabled: true,
        dismiss: None,
        movable: None,
    }
}

impl<M> Item<M> {
    /// A second, quieter line.
    pub fn detail(mut self, text: impl Into<String>) -> Self {
        self.detail = text.into();
        self
    }

    /// What the row is set to, at its end, with a mark that choosing it changes it.
    pub fn value(mut self, text: impl Into<String>) -> Self {
        self.value = text.into();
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

    /// Whether it can be used now. One that cannot is drawn faded and answers nothing.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Swiping the row away gives `message`, for the application to take it off the list.
    pub fn dismiss(mut self, message: M) -> Self {
        self.dismiss = Some(message);
        self
    }

    /// Marks it as chosen or not, among others that may be.
    pub fn selected(mut self, on: bool) -> Self {
        self.selected = Some(on);
        self
    }

    /// Shows it as the one in use now, such as the song playing.
    pub fn marked(mut self, on: bool) -> Self {
        self.marked = on;
        self
    }

    /// How much of something is used, out of 1000, under the words.
    pub fn progress(mut self, done: u32) -> Self {
        self.progress = Some(done);
        self
    }
}

impl<M> Item<M> {
    /// How wide the words of a row `width` pixels wide can be: what the picture and what is at
    /// the end leave.
    pub(crate) fn words_width(&self, units: super::Units, width: u32) -> u32 {
        let start = units.px(if self.art.is_some() { 56 } else { 16 });
        let handle = if self.movable.is_some() {
            units.px(48)
        } else {
            0
        };
        let end = handle
            + units.px(match self.accessory {
                // About as wide as the value is, up to what it is cut at.
                Accessory::None if !self.value.is_empty() => {
                    (40 + 9 * self.value.chars().count() as u32).min(200)
                }
                Accessory::None if self.selected.is_none() => 16,
                _ => 76,
            });
        width.saturating_sub(start + end)
    }
}
