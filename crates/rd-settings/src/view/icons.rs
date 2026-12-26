//! The pictures beside rows: white line drawings in coloured circles. Offsets are in pixels
//! from the circle's centre.

use rd_settings_kit::Icon;
use rd_ui::{Canvas, Fonts, Ink, Rect};

const WHITE: u32 = 0xFF_FFFF;
/// Of the circle.
const RADIUS: u32 = 32;

/// Lines of one drawing, about the circle's centre.
struct Pen<'a> {
    canvas: &'a mut Canvas,
    ink: Ink,
    x: u32,
    y: u32,
}

impl Pen<'_> {
    /// Joins the points in turn.
    fn line(&mut self, points: &[(i32, i32)]) {
        let at = |(dx, dy): (i32, i32)| (self.x as i32 + dx, self.y as i32 + dy);
        for pair in points.windows(2) {
            self.canvas
                .line(&mut self.ink, at(pair[0]), at(pair[1]), 2, WHITE);
        }
    }
}

/// Draws an icon centred on `x`, `y`. `title` gives [`Icon::Letter`] its letter.
pub(super) fn draw(canvas: &mut Canvas, fonts: &Fonts, icon: Icon, title: &str, x: u32, y: u32) {
    let colour = match icon {
        Icon::None => return,
        Icon::Network => 0x2F_7DD1,
        Icon::Apps => 0x2F_9E6B,
        Icon::Privacy => 0x7C_5CD6,
        Icon::Storage => 0xC2_417A,
        Icon::Display => 0xD9_5B35,
        Icon::About => 0x6A_6478,
        Icon::Letter(colour) => colour,
    };
    canvas.circle(x, y, RADIUS, colour);
    let (width, height) = canvas.size();
    let ink = Ink::new(width, height);
    let mut pen = Pen { canvas, ink, x, y };
    match icon {
        Icon::None => {}
        Icon::Network => wifi(&mut pen),
        Icon::Apps => grid(&mut pen),
        Icon::Privacy => shield(&mut pen),
        Icon::Storage => drives(&mut pen, colour),
        Icon::Display => sun(&mut pen),
        Icon::About => information(&mut pen),
        Icon::Letter(_) => initial(&mut pen, fonts, title),
    }
}

/// A dot under two arcs.
fn wifi(pen: &mut Pen) {
    pen.canvas.circle(pen.x, pen.y + 12, 4, WHITE);
    pen.line(&[(-9, 4), (-4, 0), (0, -1), (4, 0), (9, 4)]);
    pen.line(&[(-16, -4), (-8, -11), (0, -13), (8, -11), (16, -4)]);
}

/// Four squares.
fn grid(pen: &mut Pen) {
    for (dx, dy) in [(0, 0), (18, 0), (0, 18), (18, 18)] {
        let square = Rect::new(pen.x - 15 + dx, pen.y - 15 + dy, 12, 12);
        pen.canvas.round(square, 3.0, WHITE, 255);
    }
}

/// A shield with a tick in it.
fn shield(pen: &mut Pen) {
    pen.line(&[
        (0, -17),
        (14, -11),
        (12, 6),
        (0, 17),
        (-12, 6),
        (-14, -11),
        (0, -17),
    ]);
    pen.line(&[(-6, 0), (-1, 5), (7, -5)]);
}

/// Two drive units, each with a light in the circle's colour.
fn drives(pen: &mut Pen, light: u32) {
    for top in [pen.y - 14, pen.y + 2] {
        pen.canvas
            .round(Rect::new(pen.x - 16, top, 32, 12), 4.0, WHITE, 255);
        pen.canvas.circle(pen.x + 9, top + 6, 2, light);
    }
}

fn sun(pen: &mut Pen) {
    pen.canvas.circle(pen.x, pen.y, 8, WHITE);
    for (dx, dy) in [(0, 1), (1, 0), (0, -1), (-1, 0)] {
        pen.line(&[(dx * 13, dy * 13), (dx * 17, dy * 17)]);
    }
    for (dx, dy) in [(1, 1), (1, -1), (-1, 1), (-1, -1)] {
        pen.line(&[(dx * 9, dy * 9), (dx * 12, dy * 12)]);
    }
}

/// A letter "i".
fn information(pen: &mut Pen) {
    pen.canvas.circle(pen.x, pen.y - 11, 4, WHITE);
    pen.line(&[(0, -1), (0, 14)]);
}

fn initial(pen: &mut Pen, fonts: &Fonts, title: &str) {
    let letter: String = title.chars().take(1).flat_map(char::to_uppercase).collect();
    let left = pen.x - fonts.semibold.width(&letter, 30.0) / 2;
    pen.canvas
        .text(&fonts.semibold, &letter, left, pen.y - 19, 30.0, WHITE);
}

/// The sign for search. `behind` is the colour around it, which shows through its ring.
pub(super) fn magnifier(canvas: &mut Canvas, x: u32, y: u32, colour: u32, behind: u32) {
    canvas.circle(x - 3, y - 3, 13, colour);
    canvas.circle(x - 3, y - 3, 9, behind);
    let (width, height) = canvas.size();
    let (x, y) = (x as i32, y as i32);
    canvas.line(
        &mut Ink::new(width, height),
        (x + 6, y + 6),
        (x + 13, y + 13),
        2,
        colour,
    );
}
