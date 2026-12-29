//! Sizes that do not depend on the screen. The device's profile says how many pixels a unit is, so
//! that a part is as large in the hand whatever the number of pixels.

use crate::Rect;

/// The widest a column of content grows; wider screens have room either side of it.
const COLUMN: u32 = 600;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Units {
    /// Pixels to a unit.
    pub scale: f32,
    pub area: Rect,
}

impl Units {
    /// As this device's profile has it.
    pub fn of(area: Rect) -> Self {
        let scale = rd_interfaces::device::profile().scale;
        Self { scale, area }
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
