//! One picture to look at closely.

use super::Image;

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
