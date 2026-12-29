//! A rectangle of the screen.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl Rect {
    pub const fn new(x: u32, y: u32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Whether a position relative to the surface is inside. Positions may be negative.
    pub fn contains(&self, x: i32, y: i32) -> bool {
        let inside = |v: i32, start: u32, length: u32| {
            u32::try_from(v).is_ok_and(|v| v >= start && v - start < length)
        };
        inside(x, self.x, self.width) && inside(y, self.y, self.height)
    }
}
