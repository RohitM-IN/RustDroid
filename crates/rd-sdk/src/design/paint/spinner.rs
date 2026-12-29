//! Dots in a ring, the brightest going round.

use crate::Rect;
use crate::design::Units;
use rd_ui::skin::Brush;

/// Where each dot is from the middle, in hundredths of the ring's radius.
const RING: [(i32, i32); 8] = [
    (0, -100),
    (71, -71),
    (100, 0),
    (71, 71),
    (0, 100),
    (-71, 71),
    (-100, 0),
    (-71, -71),
];

pub(super) fn spinner(brush: &mut Brush, units: Units, area: Rect, turn: u32) {
    let accent = brush.theme.accent;
    let radius = units.px(16) as i32;
    let dot = units.px(4);
    let middle = (
        (area.x + area.width / 2) as i32,
        (area.y + area.height / 2) as i32,
    );
    for (at, (x, y)) in (0u32..).zip(RING) {
        // How many steps since the brightest was here.
        let since = (turn % 8 + 8 - at) % 8;
        let alpha = 255 - since * 28;
        let left = (middle.0 + x * radius / 100).max(0) as u32;
        let top = (middle.1 + y * radius / 100).max(0) as u32;
        let square = Rect::new(
            left.saturating_sub(dot),
            top.saturating_sub(dot),
            dot * 2,
            dot * 2,
        );
        brush.canvas.round(square, dot as f32, accent, alpha as u8);
    }
}
