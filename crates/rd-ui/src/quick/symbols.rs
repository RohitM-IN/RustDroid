//! The line symbols of quick settings, drawn on a square 48 units across.

use crate::{Canvas, Ink, Rect};

/// What a button shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Symbol {
    Airplane,
    Bluetooth,
    Brightness,
    Calculator,
    Data,
    Edit,
    Flashlight,
    Hotspot,
    Location,
    Lock,
    Moon,
    More,
    Mute,
    Next,
    Note,
    Pause,
    Play,
    Previous,
    Rotate,
    Settings,
    Speaker,
    Theme,
    Vibrate,
    Wifi,
}

/// Where the strokes go: units from the middle, on a symbol `side` pixels across.
struct Pen<'a> {
    canvas: &'a mut Canvas,
    ink: &'a mut Ink,
    centre: (f32, f32),
    unit: f32,
    colour: u32,
}

impl Pen<'_> {
    fn at(&self, (x, y): (i32, i32)) -> (i32, i32) {
        (
            (self.centre.0 + x as f32 * self.unit) as i32,
            (self.centre.1 + y as f32 * self.unit) as i32,
        )
    }

    /// A round-ended stroke through these points.
    fn stroke(&mut self, points: &[(i32, i32)]) {
        let width = (2.0 * self.unit).round().max(1.0) as u32;
        self.ink.clear();
        for pair in points.windows(2) {
            let (from, to) = (self.at(pair[0]), self.at(pair[1]));
            self.canvas.line(self.ink, from, to, width, self.colour);
        }
    }

    /// Part of a circle, from one angle to another in degrees, clockwise from the right.
    fn arc(&mut self, (x, y): (i32, i32), radius: f32, from: i32, to: i32) {
        let points: Vec<_> = (0..=12)
            .map(|step| {
                let degrees = from + (to - from) * step / 12;
                let (sin, cos) = (degrees as f32).to_radians().sin_cos();
                (
                    x + (radius * cos).round() as i32,
                    y + (radius * sin).round() as i32,
                )
            })
            .collect();
        self.stroke(&points);
    }

    /// A rounded rectangle, given by its corner and size in units.
    fn block(&mut self, (x, y): (i32, i32), (width, height): (i32, i32), radius: f32) {
        let (left, top) = self.at((x, y));
        let area = Rect::new(
            left.max(0) as u32,
            top.max(0) as u32,
            (width as f32 * self.unit) as u32,
            (height as f32 * self.unit) as u32,
        );
        self.canvas
            .round(area, radius * self.unit, self.colour, 255);
    }

    fn dot(&mut self, x: i32, y: i32, radius: i32) {
        self.block(
            (x - radius, y - radius),
            (radius * 2, radius * 2),
            radius as f32,
        );
    }

    /// A solid arrow head of this half height, pointing right, or left when `back`.
    fn arrow(&mut self, x: i32, half: i32, back: bool) {
        let (middle_x, middle_y) = self.at((x, 0));
        let half = (half as f32 * self.unit) as i32;
        for row in -half..=half {
            let width = (half - row.abs()) * 3 / 2;
            let left = if back { middle_x - width } else { middle_x };
            let line = Rect::new(
                left.max(0) as u32,
                (middle_y + row).max(0) as u32,
                width as u32,
                1,
            );
            self.canvas.fill(line, self.colour);
        }
    }
}

/// `colour` three quarters of the way to what is drawn at `at`.
fn dimmed(canvas: &Canvas, (x, y): (u32, u32), colour: u32) -> u32 {
    let start = (y * canvas.size().0 + x) as usize * 4;
    let behind = canvas.pixels().get(start..start + 3);
    let behind = behind.map_or(0, |p| u32::from_le_bytes([p[0], p[1], p[2], 0]));
    let part = |shift: u32| {
        let (front, back) = ((colour >> shift) & 0xFF, (behind >> shift) & 0xFF);
        ((front + 3 * back) / 4) << shift
    };
    part(16) | part(8) | part(0)
}

/// The Wi-Fi symbol about `centre`, with as many of its three arcs in `colour` as the signal
/// reaches, and the others dimmed most of the way into what is behind.
pub fn signal(
    canvas: &mut Canvas,
    ink: &mut Ink,
    centre: (u32, u32),
    side: u32,
    reach: u8,
    colour: u32,
) {
    let rest = dimmed(canvas, centre, colour);
    let mut pen = Pen {
        canvas,
        ink,
        centre: (centre.0 as f32, centre.1 as f32),
        unit: side as f32 / 48.0,
        colour,
    };
    pen.dot(0, 13, 4);
    for (at, radius) in [13.0, 23.0, 32.0].into_iter().enumerate() {
        pen.colour = if at < usize::from(reach) {
            colour
        } else {
            rest
        };
        pen.arc((0, 13), radius, 227, 313);
    }
}

impl Symbol {
    /// Draws it about `centre`, `side` pixels across. `ink` must be of the canvas's size.
    pub fn draw(
        self,
        canvas: &mut Canvas,
        ink: &mut Ink,
        centre: (u32, u32),
        side: u32,
        colour: u32,
    ) {
        let mut pen = Pen {
            canvas,
            ink,
            centre: (centre.0 as f32, centre.1 as f32),
            unit: side as f32 / 48.0,
            colour,
        };
        let p = &mut pen;
        match self {
            Self::Airplane => {
                p.stroke(&[(0, -18), (0, 16)]);
                p.stroke(&[(-19, 6), (0, -5), (19, 6)]);
                p.stroke(&[(-8, 19), (0, 13), (8, 19)]);
            }
            Self::Bluetooth => p.stroke(&[
                (-11, -10),
                (11, 10),
                (0, 20),
                (0, -20),
                (11, -10),
                (-11, 10),
            ]),
            Self::Brightness => {
                p.dot(0, 0, 8);
                for (x, y) in [
                    (0, 1),
                    (1, 1),
                    (1, 0),
                    (1, -1),
                    (0, -1),
                    (-1, -1),
                    (-1, 0),
                    (-1, 1),
                ] {
                    let far = if x != 0 && y != 0 { 13 } else { 18 };
                    p.dot(x * far, y * far, 3);
                }
            }
            Self::Calculator => {
                p.stroke(&[(-17, -9), (-5, -9)]);
                p.stroke(&[(-11, -15), (-11, -3)]);
                p.stroke(&[(5, -9), (17, -9)]);
                p.stroke(&[(-15, 6), (-7, 14)]);
                p.stroke(&[(-15, 14), (-7, 6)]);
                p.stroke(&[(5, 7), (17, 7)]);
                p.stroke(&[(5, 14), (17, 14)]);
            }
            Self::Data => {
                p.stroke(&[(-9, 17), (-9, -17), (-18, -8)]);
                p.stroke(&[(9, -17), (9, 17), (18, 8)]);
            }
            Self::Edit => {
                p.stroke(&[(-16, 16), (-14, 7), (9, -16), (16, -9), (-7, 14), (-16, 16)]);
            }
            Self::Flashlight => {
                p.block((-10, -19), (20, 8), 2.0);
                p.stroke(&[(-9, -9), (-5, -2), (-5, 17), (5, 17), (5, -2), (9, -9)]);
                p.dot(0, 5, 2);
            }
            Self::Hotspot => {
                p.dot(0, 0, 4);
                p.arc((0, 0), 11.0, 135, 405);
                p.arc((0, 0), 20.0, 135, 405);
            }
            Self::Location => {
                p.arc((0, -5), 13.0, 140, 400);
                p.stroke(&[(-10, 3), (0, 19), (10, 3)]);
                p.dot(0, -5, 4);
            }
            Self::Lock => {
                p.arc((0, -7), 9.0, 180, 360);
                p.stroke(&[(-9, -7), (-9, 0)]);
                p.stroke(&[(9, -7), (9, 0)]);
                p.block((-15, -2), (30, 22), 5.0);
            }
            Self::Moon => {
                p.arc((0, 0), 17.0, 40, 290);
                p.arc((10, -9), 13.0, 85, 245);
            }
            Self::More => {
                for y in [-14, 0, 14] {
                    p.dot(0, y, 4);
                }
            }
            Self::Mute => {
                p.stroke(&[
                    (-12, 9),
                    (-9, 4),
                    (-9, -5),
                    (-4, -13),
                    (4, -13),
                    (9, -5),
                    (9, 4),
                    (12, 9),
                    (-12, 9),
                ]);
                p.stroke(&[(-3, 16), (3, 16)]);
                p.stroke(&[(-17, -17), (17, 17)]);
            }
            Self::Next => {
                p.arrow(-13, 14, false);
                p.block((8, -14), (5, 28), 2.0);
            }
            Self::Previous => {
                p.arrow(13, 14, true);
                p.block((-13, -14), (5, 28), 2.0);
            }
            Self::Note => {
                p.stroke(&[(-7, 11), (-7, -12), (14, -17), (14, 6)]);
                p.dot(-12, 12, 6);
                p.dot(9, 8, 6);
            }
            Self::Pause => {
                p.block((-12, -16), (8, 32), 3.0);
                p.block((4, -16), (8, 32), 3.0);
            }
            Self::Play => p.arrow(-11, 17, false),
            Self::Rotate => {
                p.stroke(&[(-13, -1), (1, -13), (13, 1), (-1, 13), (-13, -1)]);
                p.arc((0, 0), 20.0, 300, 360);
                p.arc((0, 0), 20.0, 120, 180);
            }
            Self::Settings => {
                for (y, knob) in [(-12, 7), (0, -8), (12, 4)] {
                    p.stroke(&[(-17, y), (17, y)]);
                    p.dot(knob, y, 5);
                }
            }
            Self::Speaker => {
                p.stroke(&[
                    (-17, -6),
                    (-9, -6),
                    (1, -15),
                    (1, 15),
                    (-9, 6),
                    (-17, 6),
                    (-17, -6),
                ]);
                p.arc((2, 0), 10.0, -50, 50);
                p.arc((2, 0), 17.0, -50, 50);
            }
            Self::Theme => {
                p.arc((0, 0), 17.0, 0, 360);
                for x in [2, 5, 8, 11] {
                    let half = if x > 8 { 9 } else { 13 };
                    p.stroke(&[(x, -half), (x, half)]);
                }
            }
            Self::Vibrate => {
                p.block((-8, -17), (16, 34), 4.0);
                p.stroke(&[(-15, -9), (-15, 9)]);
                p.stroke(&[(15, -9), (15, 9)]);
                p.stroke(&[(-21, -4), (-21, 4)]);
                p.stroke(&[(21, -4), (21, 4)]);
            }
            Self::Wifi => {
                p.dot(0, 13, 4);
                p.arc((0, 13), 13.0, 225, 315);
                p.arc((0, 13), 23.0, 225, 315);
                p.arc((0, 13), 32.0, 228, 312);
            }
        }
    }
}
