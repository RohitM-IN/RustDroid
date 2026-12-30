//! The larger parts: pictures, grids of buttons, long lists and what is drawn by hand.

use super::item::{Art, Item};
use super::{Height, Tone, Units};
use crate::{Canvas, Fonts, Picture, Rect, Theme};
use std::fmt;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

/// A picture to show. Two are the same if they are the same one, not merely alike.
#[derive(Clone)]
pub struct Image(pub(crate) Rc<Picture>);

impl Image {
    pub fn new(picture: Picture) -> Self {
        Self(Rc::new(picture))
    }
}

impl From<Rc<Picture>> for Image {
    fn from(picture: Rc<Picture>) -> Self {
        Self(picture)
    }
}

impl PartialEq for Image {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for Image {}

impl Hash for Image {
    fn hash<H: Hasher>(&self, state: &mut H) {
        Rc::as_ptr(&self.0).hash(state);
    }
}

impl fmt::Debug for Image {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Image")
    }
}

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

/// What to draw on, for a [`Drawing`].
pub struct Paint<'a> {
    pub canvas: &'a mut Canvas,
    pub fonts: &'a Fonts,
    pub theme: Theme,
    /// All of the drawing's own picture: draw from its top left corner.
    pub area: Rect,
    pub units: Units,
}

/// Where a drawing was tapped, from its top left corner, and how large it is, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// A part the application draws itself, for what no other part shows.
pub struct Drawing<M> {
    pub(crate) height: Height,
    /// Changes when the picture does. Without one it is drawn every time.
    pub(crate) key: Option<u64>,
    pub(crate) draw: Rc<dyn Fn(Paint<'_>)>,
    pub(crate) tap: Option<Rc<dyn Fn(Point) -> M>>,
    pub(crate) drag: Option<fn(i32) -> M>,
}

impl<M> Drawing<M> {
    pub fn new(height: Height, draw: impl Fn(Paint<'_>) + 'static) -> Self {
        Self {
            height,
            key: None,
            draw: Rc::new(draw),
            tap: None,
            drag: None,
        }
    }

    /// The picture is kept until `key` changes.
    pub fn key(mut self, key: u64) -> Self {
        self.key = Some(key);
        self
    }

    pub fn tap(mut self, message: impl Fn(Point) -> M + 'static) -> Self {
        self.tap = Some(Rc::new(message));
        self
    }

    /// A finger dragged over it gives how far down, in pixels, and does not scroll the page.
    pub fn drag(mut self, message: fn(i32) -> M) -> Self {
        self.drag = Some(message);
        self
    }
}

/// What fingers do to a picture being looked at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Gesture {
    /// Two fingers moved apart or together, around a place in pixels of the screen.
    Pinch(f32, i32, i32),
    /// Moved across and down, in pixels.
    Pan(i32, i32),
    /// Flicked to the next (1) or the one before (-1).
    Swipe(isize),
}

/// One picture filling what is left of the screen, to zoom and move about.
#[derive(Debug, Clone)]
pub struct Viewer<M> {
    pub(crate) picture: Option<Image>,
    /// Percent of the size that fits.
    pub(crate) zoom: u32,
    pub(crate) moved: (i32, i32),
    pub(crate) gesture: fn(Gesture) -> M,
}

macro_rules! by_hand {
    ($type:ident { $($field:ident),* }) => {
        impl<M> Clone for $type<M> {
            fn clone(&self) -> Self {
                Self { $($field: self.$field.clone()),* }
            }
        }

        impl<M> fmt::Debug for $type<M> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(stringify!($type))
            }
        }
    };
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
by_hand!(Drawing {
    height,
    key,
    draw,
    tap,
    drag
});
