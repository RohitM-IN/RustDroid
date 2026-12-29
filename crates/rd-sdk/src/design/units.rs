//! Sizes that do not depend on the screen. A phone is taken to be 360 units across its narrower
//! side, so that a part is as large in the hand whatever the number of pixels.

use crate::Rect;

/// The widest a column of content grows; wider screens have room either side of it.
const COLUMN: u32 = 600;
const NARROW: f32 = 360.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Units {
    /// Pixels to a unit.
    pub scale: f32,
    pub area: Rect,
}

impl Units {
    pub fn of(area: Rect) -> Self {
        Self {
            scale: area.width.min(area.height) as f32 / NARROW,
            area,
        }
    }

    pub fn px(&self, units: u32) -> u32 {
        (units as f32 * self.scale).round() as u32
    }

    /// The left edge and width of the column that content is in.
    pub fn column(&self) -> (u32, u32) {
        let width = self.area.width.min(self.px(COLUMN));
        (self.area.x + (self.area.width - width) / 2, width)
    }

    /// The look's text sizes are for a screen two pixels to a unit.
    pub fn text(&self, size: f32) -> f32 {
        size * self.scale / 2.0
    }
}
