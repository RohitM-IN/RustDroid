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
    Play,
    Pause,
    Stop,
    Flag,
    Reset,
    Alarm,
    Globe,
    Stopwatch,
    Hourglass,
    SkipBack,
    SkipForward,
    Music,
    Folder,
    Undo,
    Redo,
}

/// The strokes of a symbol, on a square 100 across around its middle.
fn strokes(icon: Icon) -> &'static [(i32, i32, i32, i32)] {
    match icon {
        // The bar beside the triangle, which is filled.
        Icon::SkipBack => &[(-24, -26, -24, 26)],
        Icon::SkipForward => &[(24, -26, 24, 26)],
        // The stem and flag of a note, whose head is filled.
        Icon::Music => &[(8, 24, 8, -34), (8, -34, 30, -22)],
        // An arrow that turns back on itself.
        Icon::Undo => &[
            (-30, -12, -10, -32),
            (-30, -12, -10, 8),
            (-30, -12, 12, -12),
            (12, -12, 28, 2),
            (28, 2, 28, 16),
            (28, 16, 12, 30),
            (12, 30, -10, 30),
        ],
        Icon::Redo => &[
            (30, -12, 10, -32),
            (30, -12, 10, 8),
            (30, -12, -12, -12),
            (-12, -12, -28, 2),
            (-28, 2, -28, 16),
            (-28, 16, -12, 30),
            (-12, 30, 10, 30),
        ],
        Icon::Folder => &[
            (-36, -26, -12, -26),
            (-12, -26, -2, -14),
            (-36, -14, 36, -14),
            (36, -14, 36, 28),
            (36, 28, -36, 28),
            (-36, 28, -36, -26),
        ],
        Icon::Add => &[(-40, 0, 40, 0), (0, -40, 0, 40)],
        Icon::Close => &[(-30, -30, 30, 30), (-30, 30, 30, -30)],
        Icon::Check => &[(-36, 2, -10, 28), (-10, 28, 38, -24)],
        Icon::Menu => &[(-40, -26, 40, -26), (-40, 0, 40, 0), (-40, 26, 40, 26)],
        // Each a stroke of no length, which is a dot.
        Icon::More => &[(0, -32, 0, -32), (0, 0, 0, 0), (0, 32, 0, 32)],
        Icon::Search => &[(12, 12, 38, 38)],
        Icon::Previous => &[(14, -34, -18, 0), (-18, 0, 14, 34)],
        Icon::Next => &[(-14, -34, 18, 0), (18, 0, -14, 34)],
        Icon::Pause => &[(-16, -28, -16, 28), (16, -28, 16, 28)],
        Icon::Flag => &[(-22, -34, -22, 36), (-22, -32, 26, -18), (26, -18, -22, -2)],
        // Most of a circle, with a head where it ends.
        Icon::Reset => &[
            (0, -30, 21, -21),
            (21, -21, 30, 0),
            (30, 0, 21, 21),
            (21, 21, 0, 30),
            (0, 30, -21, 21),
            (-21, 21, -30, 0),
            (-30, 0, -22, -20),
            (-22, -20, -38, -18),
            (-22, -20, -18, -4),
        ],
        // The hands, and the bells over them.
        Icon::Alarm => &[
            (0, 6, 0, -14),
            (0, 6, 14, 12),
            (-38, -22, -22, -38),
            (22, -38, 38, -22),
        ],
        Icon::Globe => &[
            (-34, 0, 34, 0),
            (0, -34, -16, -18),
            (-16, -18, -16, 18),
            (-16, 18, 0, 34),
            (0, -34, 16, -18),
            (16, -18, 16, 18),
            (16, 18, 0, 34),
        ],
        Icon::Stopwatch => &[(-10, -40, 10, -40), (0, -40, 0, -26), (0, 8, 0, -10)],
        Icon::Hourglass => &[
            (-24, -36, 24, -36),
            (-24, 36, 24, 36),
            (-20, -36, -20, -26),
            (-20, -26, 20, 26),
            (20, 26, 20, 36),
            (20, -36, 20, -26),
            (20, -26, -20, 26),
            (-20, 26, -20, 36),
        ],
        // Filled, so drawn row by row instead.
        Icon::Play | Icon::Stop => &[],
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
    // A circle of its own, by how far down its middle is and how wide it is.
    let round = match icon {
        Icon::Alarm => Some((6, 0.30)),
        Icon::Globe => Some((0, 0.34)),
        Icon::Stopwatch => Some((8, 0.32)),
        _ => None,
    };
    if let Some((down, radius)) = round {
        let (x, y) = at(0, down);
        let centre = (x.max(0) as u32, y.max(0) as u32);
        canvas.ring(centre, side as f32 * radius, thick as f32, colour, 255);
    }
    if icon == Icon::Music {
        let (x, y) = at(-6, 24);
        let centre = (x.max(0) as u32, y.max(0) as u32);
        canvas.circle(centre.0, centre.1, side * 15 / 100, colour);
    }
    if matches!(
        icon,
        Icon::Play | Icon::Stop | Icon::SkipBack | Icon::SkipForward
    ) {
        for y in -28..=28 {
            let (from, to) = match icon {
                Icon::Stop => (-24, 24),
                Icon::SkipForward => (-24, -24 + 38 * (28 - i32::abs(y)) / 28),
                Icon::SkipBack => (24 - 38 * (28 - i32::abs(y)) / 28, 24),
                // Narrower towards the top and the bottom.
                _ => (-18, -18 + 52 * (28 - i32::abs(y)) / 28),
            };
            canvas.line(&mut ink, at(from, y), at(to, y), thick, colour);
        }
    }
    let dots = icon == Icon::More;
    let radius = if dots { thick * 2 } else { thick };
    for &(x, y, to_x, to_y) in strokes(icon) {
        canvas.line(&mut ink, at(x, y), at(to_x, to_y), radius, colour);
    }
}
