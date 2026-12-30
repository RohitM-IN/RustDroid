//! Sizes that do not depend on the screen. The device's profile says how many pixels a unit is, so
//! that a part is as large in the hand whatever the number of pixels.

use crate::Rect;

/// The widest a column of content grows; wider screens have room either side of it.
const COLUMN: u32 = 600;
/// As [`COLUMN`], for a page of two panes, which also shows both from this width.
const PANES: u32 = 1200;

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
        self.column_of(COLUMN)
    }

    /// As [`Units::column`], for a page of two panes.
    pub(super) fn panes_column(&self) -> (u32, u32) {
        self.column_of(PANES)
    }

    /// Whether two panes fit side by side.
    pub(super) fn two_panes(&self) -> bool {
        self.area.width >= self.px(COLUMN)
    }

    fn column_of(&self, widest: u32) -> (u32, u32) {
        let width = self.area.width.min(self.px(widest));
        (self.area.x + (self.area.width - width) / 2, width)
    }

    /// The look's text sizes are for a screen two pixels to a unit.
    pub fn text(&self, size: f32) -> f32 {
        size * self.scale / 2.0
    }
}
