//! The kinds of part a page is made of.

use super::item::Item;
use super::parts::{Drawing, Grid, Image, Rows, Tiles, Viewer};
use super::{TextStyle, Tone};
use crate::design::{Icon, Piece};
use crate::{Keys, Typed};

/// Where a line of figures sits across its room.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Start,
    Middle,
    End,
}

/// How the parts of a group share out room along it that none of them takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Justify {
    #[default]
    Start,
    Middle,
    End,
    /// The first and last at the ends, and as much between each two.
    Between,
}

/// How tall a part is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Height {
    /// In units, which are as large in the hand on every screen.
    Units(u32),
    /// What the other parts leave.
    Fill,
}

/// One line of [`crate::design::Figures`].
#[derive(Debug, Clone)]
pub(crate) struct Figure {
    pub(crate) text: String,
    pub(crate) style: TextStyle,
    pub(crate) muted: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct Chip<M> {
    pub(crate) label: String,
    pub(crate) on: bool,
    pub(crate) message: M,
}

/// How the nodes held by another are set out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Group {
    /// Side by side, sharing the width.
    Row,
    /// One below another.
    Column,
    /// One below another, on a card.
    Card,
    /// One below another in a box so many units tall, which a finger scrolls; with 0 it is
    /// as tall as what holds it.
    Scroll(u32),
    /// Two boxes, side by side where the screen is wide enough. Where it is not, only the
    /// second shows while `open`, and only the first otherwise.
    Panes { open: bool },
    /// Over the bottom of the page, which it dims, as tall as what is in it.
    Sheet,
}

/// A piece of text: a header, a note, a paragraph or one of the application's own.
#[derive(Debug, Clone)]
pub(crate) struct Label {
    pub(crate) text: String,
    pub(crate) style: TextStyle,
    pub(crate) muted: bool,
    /// The height of each line in units, where it goes on to as many as it needs. Without it
    /// there is one line, cut short where there is not the room.
    pub(crate) step: Option<u32>,
    /// Room at each side, in units.
    pub(crate) inset: u32,
}

#[derive(Debug, Clone)]
pub(crate) enum Block<M> {
    /// Holds other nodes, which only a group does.
    Group {
        kind: Group,
        tap: Option<M>,
        hold: Option<M>,
    },
    Label(Label),
    /// A button that is a symbol alone. Its name shows while a finger rests on it.
    Icon {
        icon: Icon,
        name: String,
        message: M,
    },
    /// A paragraph of pieces in different styles.
    Rich(Vec<Piece<M>>),
    /// Room between groups.
    Gap,
    Space(Height),
    Item(Item<M>),
    Button {
        label: String,
        message: M,
        tone: Tone,
    },
    /// Choices that may each be on or off, on as many lines as they need.
    Chips(Vec<Chip<M>>),
    /// A line across, between things that differ.
    Divider,
    /// One line of typed text.
    Input {
        value: String,
        hint: String,
        typed: Typing<M>,
        /// What the keyboard shows for it.
        keys: Keys,
        /// What Enter gives.
        submit: Option<M>,
        /// Shown as dots, and not copied.
        secret: bool,
    },
    /// Lines of typed text, filling the rest of the screen.
    Editor {
        value: String,
        typed: Typing<M>,
    },
    /// Out of 1000.
    Progress(u32),
    /// Turns while something is waited for.
    Spinner,
    /// Said where there is nothing to list.
    Empty {
        title: String,
        hint: String,
    },
    /// Large lines, as a clock's or a calculator's.
    Figures {
        lines: Vec<Figure>,
        align: Align,
        card: bool,
        height: Height,
        hold: Option<M>,
    },
    Grid(Grid<M>),
    /// What the application draws itself.
    Drawing(Drawing<M>),
    Slider {
        /// Out of 1000.
        done: u32,
        changed: fn(u32) -> M,
    },
    Segmented {
        chosen: usize,
        options: Vec<(String, M)>,
    },
    Stepper {
        title: String,
        value: String,
        less: M,
        more: M,
    },
    Picture {
        picture: Image,
        height: u32,
        tap: Option<M>,
    },
    Viewer(Viewer<M>),
    List(Rows<M>),
    Tiles(Tiles<M>),
    /// The way to where this is, the last part being here.
    Crumbs(Vec<(String, M)>),
}

/// What typing into a block tells the application.
pub(crate) enum Typing<M> {
    /// Each key, which the application applies itself: the cursor stays at the end.
    Keys(fn(Typed) -> M),
    /// The whole of the text after a key, typed at a cursor a tap moves.
    Whole(fn(String) -> M),
}

impl<M> std::fmt::Debug for Typing<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Keys(_) => "Keys",
            Self::Whole(_) => "Whole",
        })
    }
}

impl<M> Clone for Typing<M> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<M> Copy for Typing<M> {}
