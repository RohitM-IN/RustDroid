//! Cover art made from a track's name, for one that has none of its own.

use rd_sdk::{Canvas, Font, Picture, Rect};

/// Pairs of colours for covers: top and bottom.
const COVERS: [(u32, u32); 6] = [
    (0xFF_8A5C, 0xB8_2E6E),
    (0x7C_6BFF, 0x2A_1C78),
    (0x2F_C4B2, 0x14_4A7A),
    (0xF0_5C8C, 0x5B_1E8C),
    (0xF5_B342, 0xC2_3E2A),
    (0x4F_A8FF, 0x3A_2AA8),
];

/// The colours that go with a title, the same every time.
pub fn colours(title: &str) -> (u32, u32) {
    let sum = title
        .bytes()
        .fold(0_usize, |sum, b| sum.wrapping_mul(31) + usize::from(b));
    COVERS[sum % COVERS.len()]
}

/// A square cover without its light: a record's rings over the title's colours.
pub fn sleeve(canvas: &mut Canvas, area: Rect, title: &str) {
    let (top, bottom) = colours(title);
    let side = area.width;
    canvas.shaded(area, side as f32 * 0.16, top, bottom);
    let centre = (area.x + side / 2, area.y + side / 2);
    let unit = side as f32 / 100.0;
    for (radius, alpha) in [(20.0, 70), (29.0, 45), (38.0, 28)] {
        canvas.ring(
            centre,
            radius * unit,
            (unit * 0.35).max(0.8),
            0xFF_FFFF,
            alpha,
        );
    }
    canvas.circle(centre.0, centre.1, (11.0 * unit) as u32, 0xFF_FFFF);
    canvas.circle(centre.0, centre.1, (3.5 * unit).max(1.0) as u32, bottom);
}

/// A sleeve with two comets of light on it.
pub fn cover(canvas: &mut Canvas, area: Rect, title: &str) {
    sleeve(canvas, area, title);
    let side = area.width;
    let centre = (area.x + side / 2, area.y + side / 2);
    let unit = side as f32 / 100.0;
    let width = (unit * 1.2).max(1.5);
    let turn = (title.len() % 8) as f32 / 8.0;
    canvas.comet(centre, 29.0 * unit, width, turn, 0.55, 0xFF_FFFF);
    canvas.comet(centre, 38.0 * unit, width, 0.5 + turn * 0.6, 0.4, 0xFF_FFFF);
}

/// The file's own cover art in a square with the corners of the drawn ones.
pub fn framed(canvas: &mut Canvas, area: Rect, picture: &Picture) {
    let within = Rect::new(0, 0, area.width, area.height);
    let mut square = Canvas::new(area.width, area.height);
    picture.draw(&mut square, within);
    canvas.rounded(&square, area, area.width as f32 * 0.16);
}

/// As much of `text` as fits.
pub fn fitted(font: &Font, text: &str, size: f32, room: u32) -> String {
    let mut shown = text.to_owned();
    if font.width(&shown, size) <= room {
        return shown;
    }
    while !shown.is_empty() && font.width(&format!("{shown}…"), size) > room {
        shown.pop();
    }
    shown + "…"
}
