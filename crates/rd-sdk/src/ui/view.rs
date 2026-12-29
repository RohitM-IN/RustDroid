//! A part of a screen and what can be said about it.

use super::{TextStyle, Tone};
use crate::Picture;
use std::rc::Rc;

/// How much room a part takes along the row or column it is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Length {
    Fixed(u32),
    /// An equal share of what the fixed ones leave.
    Fill,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Start,
    Middle,
    End,
}

/// What lies behind a part.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Backing {
    None,
    Card,
    /// Solid, with a shadow: over everything else.
    Raised,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Kind<M> {
    Space,
    Column(Vec<View<M>>, u32),
    Row(Vec<View<M>>, u32),
    /// Items of one height, so many side by side, scrolled so far.
    List {
        items: Vec<View<M>>,
        columns: u32,
        height: u32,
        gap: u32,
        scroll: u32,
    },
    Label {
        text: String,
        style: TextStyle,
        strong: bool,
        muted: bool,
        tone: Tone,
        align: Align,
        /// Made smaller to fit, rather than cut short.
        shrink: bool,
    },
    Button(String, Tone),
    /// A large square button, as on a number pad. An accented one stands out.
    Key {
        label: String,
        accent: bool,
    },
    /// Lines of text, the end kept in view, with a cursor after it.
    Editor(String),
    /// One line being typed, showing `hint` while empty.
    Field {
        text: String,
        hint: String,
        typing: bool,
    },
    /// A track filled so far, out of 1000. One that can be slid has a knob.
    Bar {
        done: u32,
        knob: u32,
    },
    Picture(Rc<Picture>),
}

/// One part of a screen. `M` is what the application is told when it is chosen.
#[derive(Debug, Clone, PartialEq)]
pub struct View<M> {
    pub(super) kind: Kind<M>,
    pub(super) length: Length,
    /// Kept clear inside, left and right, then above and below.
    pub(super) pad: (u32, u32),
    pub(super) backing: Backing,
    /// Darkens everything around it.
    pub(super) dim: bool,
    pub(super) tap: Option<M>,
    pub(super) hold: Option<M>,
}

impl<M> View<M> {
    pub(super) fn of(kind: Kind<M>) -> Self {
        Self {
            kind,
            length: Length::Fill,
            pad: (0, 0),
            backing: Backing::None,
            dim: false,
            tap: None,
            hold: None,
        }
    }

    /// Its height in a column. In a row it would be its width: give a part of a row no height.
    pub fn height(mut self, pixels: u32) -> Self {
        self.length = Length::Fixed(pixels);
        self
    }

    /// Its width in a row.
    pub fn width(mut self, pixels: u32) -> Self {
        self.length = Length::Fixed(pixels);
        self
    }

    pub fn pad(mut self, sides: u32, ends: u32) -> Self {
        self.pad = (sides, ends);
        self
    }

    /// The room between the parts of a row or column.
    pub fn gap(mut self, pixels: u32) -> Self {
        if let Kind::Column(_, gap) | Kind::Row(_, gap) = &mut self.kind {
            *gap = pixels;
        }
        self
    }

    pub fn card(mut self) -> Self {
        self.backing = Backing::Card;
        self
    }

    /// On a solid panel with a shadow, as what comes up over a screen is.
    pub fn raised(mut self) -> Self {
        self.backing = Backing::Raised;
        self
    }

    /// Darkens everything around it, so that it is what is looked at.
    pub fn dim(mut self) -> Self {
        self.dim = true;
        self
    }

    /// Of a button or a label.
    pub fn tone(mut self, to: Tone) -> Self {
        if let Kind::Label { tone, .. } | Kind::Button(_, tone) = &mut self.kind {
            *tone = to;
        }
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

    pub fn muted(mut self) -> Self {
        if let Kind::Label { muted, .. } = &mut self.kind {
            *muted = true;
        }
        self
    }

    /// Makes a line too long for its room smaller, as far as can be read, before cutting it.
    pub fn shrink(mut self) -> Self {
        if let Kind::Label { shrink, .. } = &mut self.kind {
            *shrink = true;
        }
        self
    }

    pub fn align(mut self, to: Align) -> Self {
        if let Kind::Label { align, .. } = &mut self.kind {
            *align = to;
        }
        self
    }
}
