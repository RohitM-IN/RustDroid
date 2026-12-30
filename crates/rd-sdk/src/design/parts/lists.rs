//! Long lists and grids of tiles, made only as far as the screen shows.

use super::Image;
use crate::design::item::{Art, Item};
use std::rc::Rc;

/// Many rows of one height, of which only those on screen are made and drawn.
pub struct Rows<M> {
    pub(crate) count: usize,
    /// Rows that have a second line.
    pub(crate) detailed: bool,
    pub(crate) make: Rc<dyn Fn(usize) -> Item<M>>,
}

/// One of many in a grid: a picture with a name under it.
#[derive(Debug, Clone)]
pub struct Tile<M> {
    pub(crate) title: String,
    pub(crate) detail: String,
    pub(crate) shows: Shows,
    pub(crate) selected: Option<bool>,
    pub(crate) tap: Option<M>,
    pub(crate) hold: Option<M>,
}

/// What a tile shows above its name.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Shows {
    Art(Art),
    Image(Image),
    /// The beginning of a text.
    Lines(Vec<String>),
}

impl<M> Tile<M> {
    pub fn new(title: impl Into<String>, shows: Shows) -> Self {
        Self {
            title: title.into(),
            detail: String::new(),
            shows,
            selected: None,
            tap: None,
            hold: None,
        }
    }

    pub fn detail(mut self, text: impl Into<String>) -> Self {
        self.detail = text.into();
        self
    }

    /// Marks it as chosen or not, among others that may be.
    pub fn selected(mut self, on: bool) -> Self {
        self.selected = Some(on);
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
}

/// Many tiles, of which only those on screen are made and drawn.
pub struct Tiles<M> {
    pub(crate) count: usize,
    pub(crate) columns: u32,
    pub(crate) make: Rc<dyn Fn(usize) -> Tile<M>>,
}

by_hand!(Rows {
    count,
    detailed,
    make
});
by_hand!(Tiles {
    count,
    columns,
    make
});
