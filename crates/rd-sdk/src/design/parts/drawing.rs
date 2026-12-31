//! A part the application draws itself.

use crate::design::icon::{self, Icon};
use crate::design::{Height, Units};
use crate::{Canvas, Fonts, Rect, Theme};
use std::rc::Rc;

/// What to draw on, for a [`Drawing`].
pub struct Paint<'a> {
    pub canvas: &'a mut Canvas,
    pub fonts: &'a Fonts,
    pub theme: Theme,
    /// All of the drawing's own picture: draw from its top left corner.
    pub area: Rect,
    pub units: Units,
}

impl Paint<'_> {
    /// One of the symbols buttons have, `side` pixels across in the middle of `area`.
    pub fn icon(&mut self, area: Rect, side: u32, icon: Icon, rgb: u32) {
        icon::draw(self.canvas, area, side, icon, rgb);
    }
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
    pub(crate) swipe: Option<fn(i32, i32) -> M>,
    pub(crate) touch: Option<fn(Point, Point) -> M>,
    pub(crate) lifted: Option<Rc<M>>,
}

impl<M> Drawing<M> {
    pub fn new(height: Height, draw: impl Fn(Paint<'_>) + 'static) -> Self {
        Self {
            height,
            key: None,
            draw: Rc::new(draw),
            tap: None,
            drag: None,
            swipe: None,
            touch: None,
            lifted: None,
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

    /// A finger that dragged from it gives, as it lifts, how far it went right and down.
    pub fn swipe(mut self, message: fn(i32, i32) -> M) -> Self {
        self.swipe = Some(message);
        self
    }

    /// Takes hold of a finger that lands on it, as for drawing with: each move gives where it
    /// was and where it is. The first gives where it landed as both ends or the start.
    pub fn touch(mut self, message: fn(Point, Point) -> M) -> Self {
        self.touch = Some(message);
        self
    }

    /// What a finger that [`Drawing::touch`] took hold of gives as it lifts.
    pub fn lifted(mut self, message: M) -> Self {
        self.lifted = Some(Rc::new(message));
        self
    }
}

by_hand!(Drawing {
    height,
    key,
    draw,
    tap,
    drag,
    swipe,
    touch,
    lifted
});
