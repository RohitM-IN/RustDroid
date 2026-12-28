//! The simple drawings on the buttons, made of strokes about their middle.

use rd_sdk::{Canvas, Rect};
use rd_ui::Ink;

pub type Icon = &'static [&'static [(i32, i32)]];

pub const LEFT: Icon = &[&[(7, -18), (-11, 0), (7, 18)]];
pub const RIGHT: Icon = &[&[(-7, -18), (11, 0), (-7, 18)]];
pub const HOUSE: Icon = &[
    &[(-22, 0), (0, -20), (22, 0)],
    &[(-15, -5), (-15, 20), (15, 20), (15, -5)],
];
pub const RELOAD: Icon = &[
    &[
        (12, -8),
        (6, -13),
        (-3, -13),
        (-11, -7),
        (-13, 2),
        (-9, 10),
        (-1, 14),
        (8, 12),
        (13, 5),
    ],
    &[(13, -17), (13, -7), (3, -7)],
];
pub const CROSS: Icon = &[&[(-9, -9), (9, 9)], &[(9, -9), (-9, 9)]];

/// Draws an icon in the middle of `area`.
pub fn draw(canvas: &mut Canvas, ink: &mut Ink, area: Rect, icon: Icon, colour: u32) {
    let middle = (
        (area.x + area.width / 2) as i32,
        (area.y + area.height / 2) as i32,
    );
    let at = |p: (i32, i32)| (middle.0 + p.0, middle.1 + p.1);
    for stroke in icon {
        ink.clear();
        for pair in stroke.windows(2) {
            canvas.line(ink, at(pair[0]), at(pair[1]), 3, colour);
        }
    }
}
