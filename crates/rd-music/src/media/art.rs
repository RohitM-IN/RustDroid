//! What is drawn: cover art made from a track's name, and the symbols of the controls.

use rd_sdk::{Canvas, Font, Picture, Rect, sized, sizedf};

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

/// The two comets on a cover, `turn` of the way round.
pub fn light(canvas: &mut Canvas, area: Rect, turn: f32) {
    let side = area.width;
    let centre = (area.x + side / 2, area.y + side / 2);
    let unit = side as f32 / 100.0;
    let width = (unit * 1.2).max(1.5);
    canvas.comet(centre, 29.0 * unit, width, turn, 0.55, 0xFF_FFFF);
    canvas.comet(centre, 38.0 * unit, width, 0.5 + turn * 0.6, 0.4, 0xFF_FFFF);
}

pub fn cover(canvas: &mut Canvas, area: Rect, title: &str, own: Option<&Picture>) {
    match own {
        Some(picture) => framed(canvas, area, picture),
        None => {
            sleeve(canvas, area, title);
            light(canvas, area, (title.len() % 8) as f32 / 8.0);
        }
    }
}

/// The file's own cover art in a square with the corners of the drawn ones.
pub fn framed(canvas: &mut Canvas, area: Rect, picture: &Picture) {
    let within = Rect::new(0, 0, area.width, area.height);
    let mut square = Canvas::new(area.width, area.height);
    picture.draw(&mut square, within);
    canvas.rounded(&square, area, area.width as f32 * 0.16);
}

/// A triangle pointing right, or left, filling `area`, its edges softened.
fn triangle(canvas: &mut Canvas, area: Rect, right: bool, rgb: u32) {
    for y in 0..area.height {
        let from_middle = (2 * y + 1).abs_diff(area.height);
        let width = area.width * (area.height - from_middle.min(area.height)) / area.height;
        let x = if right {
            area.x
        } else {
            area.x + area.width - width
        };
        canvas.round(Rect::new(x, area.y + y, width, 1), 0.0, rgb, 255);
    }
}

pub fn play_or_pause(canvas: &mut Canvas, (x, y): (u32, u32), side: u32, playing: bool, rgb: u32) {
    let top = y - side / 2;
    if playing {
        for left in [x - side * 2 / 5, x + side / 10] {
            let bar = Rect::new(left, top, side * 3 / 10, side);
            canvas.round(bar, side as f32 / 10.0, rgb, 255);
        }
    } else {
        // A triangle looks centred a little to the right of the middle.
        let area = Rect::new(x - side / 3, top, side * 5 / 6, side);
        triangle(canvas, area, true, rgb);
    }
}

/// The previous or next symbol.
pub fn skip(canvas: &mut Canvas, (x, y): (u32, u32), side: u32, forward: bool, rgb: u32) {
    let arrow = Rect::new(x - side / 2, y - side / 2, side * 4 / 5, side);
    let arrow = if forward {
        arrow
    } else {
        Rect::new(arrow.x + side / 5, arrow.y, arrow.width, arrow.height)
    };
    triangle(canvas, arrow, forward, rgb);
    let bar = if forward {
        x + side * 3 / 10
    } else {
        x - side / 2
    };
    canvas.round(
        Rect::new(bar, y - side / 2, side / 5, side),
        sizedf(3.0),
        rgb,
        255,
    );
}

/// Joins the points with a round-ended stroke.
fn stroke(canvas: &mut Canvas, points: &[(i32, i32)], rgb: u32) {
    let (width, height) = canvas.size();
    let mut ink = rd_ui::Ink::new(width, height);
    for pair in points.windows(2) {
        canvas.line(&mut ink, pair[0], pair[1], sized(3), rgb);
    }
}

pub fn shuffle(canvas: &mut Canvas, (x, y): (u32, u32), rgb: u32) {
    let (x, y) = (x as i32, y as i32);
    for way in [-1, 1] {
        let d = |n: i32| sizedf(n as f32) as i32;
        let end = y - d(14) * way;
        let path = [
            (x - d(22), y + d(14) * way),
            (x - d(10), y + d(14) * way),
            (x + d(8), end),
            (x + d(22), end),
        ];
        stroke(canvas, &path, rgb);
        stroke(
            canvas,
            &[
                (x + d(14), end - d(8)),
                (x + d(22), end),
                (x + d(14), end + d(8)),
            ],
            rgb,
        );
    }
}

pub fn repeat(canvas: &mut Canvas, (x, y): (u32, u32), rgb: u32) {
    let (x, y) = (x as i32, y as i32);
    let d = |n: i32| sizedf(n as f32) as i32;
    stroke(
        canvas,
        &[
            (x - d(22), y + d(2)),
            (x - d(22), y - d(12)),
            (x + d(20), y - d(12)),
        ],
        rgb,
    );
    stroke(
        canvas,
        &[
            (x + d(12), y - d(20)),
            (x + d(20), y - d(12)),
            (x + d(12), y - d(4)),
        ],
        rgb,
    );
    stroke(
        canvas,
        &[
            (x + d(22), y - d(2)),
            (x + d(22), y + d(12)),
            (x - d(20), y + d(12)),
        ],
        rgb,
    );
    stroke(
        canvas,
        &[
            (x - d(12), y + d(4)),
            (x - d(20), y + d(12)),
            (x - d(12), y + d(20)),
        ],
        rgb,
    );
}

/// An arrow head pointing down, to put a view away.
pub fn down(canvas: &mut Canvas, (x, y): (u32, u32), rgb: u32) {
    let (x, y) = (x as i32, y as i32);
    let d = |n: i32| sizedf(n as f32) as i32;
    stroke(
        canvas,
        &[(x - d(16), y - d(7)), (x, y + d(9)), (x + d(16), y - d(7))],
        rgb,
    );
}

/// Bars over the cover of the song playing. `time` in seconds moves them.
pub fn equaliser(canvas: &mut Canvas, area: Rect, time: f32, rgb: u32) {
    for (bar, speed) in [(0, 7.0_f32), (1, 9.5), (2, 8.2)] {
        let swing = (time * speed + bar as f32 * 2.1).sin() * 0.5 + 0.5;
        let height = sized(14) + (swing * sizedf(30.0)) as u32;
        let x = area.x + area.width / 2 - sized(20) + bar * sized(16);
        let y = area.y + area.height / 2 + sized(22) - height;
        canvas.round(Rect::new(x, y, sized(9), height), sizedf(4.0), rgb, 255);
    }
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
