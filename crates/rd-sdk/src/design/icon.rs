//! The small symbols of buttons, drawn with strokes so that they are sharp at any size.

use crate::{Canvas, Rect};
use rd_ui::Ink;

/// A symbol for [`crate::design::Page::icon`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Icon {
    Add,
    Close,
    Check,
    Menu,
    More,
    Search,
    Previous,
    Next,
}

/// The strokes of a symbol, on a square 100 across around its middle.
fn strokes(icon: Icon) -> &'static [(i32, i32, i32, i32)] {
    match icon {
        Icon::Add => &[(-40, 0, 40, 0), (0, -40, 0, 40)],
        Icon::Close => &[(-30, -30, 30, 30), (-30, 30, 30, -30)],
        Icon::Check => &[(-36, 2, -10, 28), (-10, 28, 38, -24)],
        Icon::Menu => &[(-40, -26, 40, -26), (-40, 0, 40, 0), (-40, 26, 40, 26)],
        // Each a stroke of no length, which is a dot.
        Icon::More => &[(0, -32, 0, -32), (0, 0, 0, 0), (0, 32, 0, 32)],
        Icon::Search => &[(12, 12, 38, 38)],
        Icon::Previous => &[(14, -34, -18, 0), (-18, 0, 14, 34)],
        Icon::Next => &[(-14, -34, 18, 0), (18, 0, -14, 34)],
    }
}

/// Draws a symbol in the middle of `area`, `side` pixels across.
pub(super) fn draw(canvas: &mut Canvas, area: Rect, side: u32, icon: Icon, colour: u32) {
    let (width, height) = canvas.size();
    let mut ink = Ink::new(width, height);
    let middle = (
        (area.x + area.width / 2) as i32,
        (area.y + area.height / 2) as i32,
    );
    let at = |x: i32, y: i32| {
        (
            middle.0 + x * side as i32 / 100,
            middle.1 + y * side as i32 / 100,
        )
    };
    let thick = (side / 18).max(1);
    if icon == Icon::Search {
        let centre = at(-8, -8);
        let centre = (centre.0.max(0) as u32, centre.1.max(0) as u32);
        let radius = side as f32 * 0.26;
        canvas.ring(centre, radius, thick as f32, colour, 255);
    }
    let dots = icon == Icon::More;
    let radius = if dots { thick * 2 } else { thick };
    for &(x, y, to_x, to_y) in strokes(icon) {
        canvas.line(&mut ink, at(x, y), at(to_x, to_y), radius, colour);
    }
}
