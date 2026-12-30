//! Buttons in a grid.

use crate::design::item::Art;
use crate::design::{Height, Tone};

/// One button of a grid: see [`crate::design::Page::grid`].
#[derive(Debug, Clone)]
pub struct Cell<M> {
    pub(crate) label: String,
    pub(crate) face: Face,
    pub(crate) tap: Option<M>,
    pub(crate) hold: Option<M>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum Face {
    Blank,
    /// Its label alone.
    Word,
    Button(Tone),
    /// Large and square, as on a number pad. An accented one stands out.
    Key(bool),
    /// A card with a picture over its name.
    Chip(Art),
}

fn cell<M>(label: impl Into<String>, face: Face, tap: Option<M>) -> Cell<M> {
    Cell {
        label: label.into(),
        face,
        tap,
        hold: None,
    }
}

impl<M> Cell<M> {
    pub fn button(label: impl Into<String>, message: M, tone: Tone) -> Self {
        cell(label, Face::Button(tone), Some(message))
    }

    pub fn key(label: impl Into<String>, message: M, accent: bool) -> Self {
        cell(label, Face::Key(accent), Some(message))
    }

    pub fn chip(label: impl Into<String>, art: Art, message: M) -> Self {
        cell(label, Face::Chip(art), Some(message))
    }

    /// A label that answers nothing, as over a column.
    pub fn word(label: impl Into<String>) -> Self {
        cell(label, Face::Word, None)
    }

    /// Room left empty.
    pub fn blank() -> Self {
        cell("", Face::Blank, None)
    }

    pub fn hold(mut self, message: M) -> Self {
        self.hold = Some(message);
        self
    }
}

/// Cells in rows of equal width.
#[derive(Debug, Clone)]
pub struct Grid<M> {
    pub(crate) columns: u32,
    pub(crate) cells: Vec<Cell<M>>,
    /// Of the whole grid.
    pub(crate) height: Height,
}
