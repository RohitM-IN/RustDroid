//! The strokes each symbol is made of.

use super::Glyph;
use crate::Canvas;
use crate::Ink;
use crate::Rect;

/// Draws on a square of 100 units a side, whose middle is (0, 0).
pub(super) struct Pen<'a> {
    pub(super) canvas: &'a mut Canvas,
    pub(super) ink: Ink,
    pub(super) middle: (f32, f32),
    pub(super) scale: f32,
    /// What it draws on, for cutting holes.
    pub(super) under: u32,
    /// What it draws in.
    pub(super) paint: u32,
}

impl Pen<'_> {
    fn at(&self, (x, y): (f32, f32)) -> (i32, i32) {
        (
            (self.middle.0 + x * self.scale).round() as i32,
            (self.middle.1 + y * self.scale).round() as i32,
        )
    }

    fn length(&self, units: i32) -> u32 {
        (units as f32 * self.scale).round().max(1.0) as u32
    }

    /// Joins places on the screen in turn.
    fn path(&mut self, points: impl Iterator<Item = (i32, i32)>) {
        let width = self.length(4).max(2);
        self.ink.clear();
        let mut from = None;
        for to in points {
            if let Some(from) = from.replace(to) {
                self.canvas.line(&mut self.ink, from, to, width, self.paint);
            }
        }
    }

    fn line(&mut self, points: &[(i32, i32)]) {
        let places: Vec<_> = points
            .iter()
            .map(|&(x, y)| self.at((x as f32, y as f32)))
            .collect();
        self.path(places.into_iter());
    }

    /// Part of a circle, in degrees clockwise from the right.
    fn arc(&mut self, (x, y): (i32, i32), radius: i32, from: i32, to: i32) {
        let places: Vec<_> = (0..=48)
            .map(|step| {
                let turn = (from as f32 + (to - from) as f32 * step as f32 / 48.0).to_radians();
                let (sin, cos) = turn.sin_cos();
                let radius = radius as f32;
                self.at((x as f32 + cos * radius, y as f32 + sin * radius))
            })
            .collect();
        self.path(places.into_iter());
    }

    /// A whole circle, as wide as a line. Draw it before what goes inside, which it clears.
    fn ring(&mut self, centre: (i32, i32), radius: i32) {
        self.dot(centre, radius + 4, self.paint);
        self.dot(centre, radius - 4, self.under);
    }

    fn filled(&mut self, x: i32, y: i32, width: i32, height: i32, round: i32, colour: u32) {
        let (left, top) = self.at((x as f32, y as f32));
        let rect = Rect::new(
            left.max(0) as u32,
            top.max(0) as u32,
            self.length(width),
            self.length(height),
        );
        self.canvas
            .round(rect, round as f32 * self.scale, colour, 255);
    }

    fn block(&mut self, x: i32, y: i32, width: i32, height: i32, round: i32) {
        self.filled(x, y, width, height, round, self.paint);
    }

    fn dot(&mut self, centre: (i32, i32), radius: i32, colour: u32) {
        let (x, y) = self.at((centre.0 as f32, centre.1 as f32));
        let radius = self.length(radius);
        self.canvas
            .circle(x.max(0) as u32, y.max(0) as u32, radius, colour);
    }

    pub(super) fn draw(&mut self, glyph: Glyph) {
        let hole = self.under;
        match glyph {
            Glyph::Settings => {
                for (y, knob) in [(-22, 12), (0, -16), (22, 4)] {
                    self.line(&[(-28, y), (28, y)]);
                    self.dot((knob, y), 9, self.paint);
                }
            }
            Glyph::Info => {
                self.ring((0, 0), 28);
                self.dot((0, -13), 5, self.paint);
                self.line(&[(0, -1), (0, 15)]);
            }
            Glyph::Sketch => {
                self.line(&[
                    (-24, 24),
                    (-20, 10),
                    (12, -22),
                    (22, -12),
                    (-10, 20),
                    (-24, 24),
                ]);
                self.line(&[(4, -14), (14, -4)]);
            }
            Glyph::Tally => {
                for x in [-21, -7, 7, 21] {
                    self.line(&[(x, -22), (x, 22)]);
                }
                self.line(&[(-30, 12), (30, -12)]);
            }
            Glyph::Browser => {
                self.ring((0, 0), 28);
                self.line(&[(-28, 0), (28, 0)]);
                self.line(&[(0, -28), (-11, -14), (-14, 0), (-11, 14), (0, 28)]);
                self.line(&[(0, -28), (11, -14), (14, 0), (11, 14), (0, 28)]);
            }
            Glyph::Camera => {
                self.block(-30, -16, 60, 42, 10);
                self.block(-12, -26, 24, 16, 5);
                self.dot((0, 5), 14, hole);
                self.dot((0, 5), 7, self.paint);
            }
            Glyph::Phone => {
                self.arc((18, -18), 40, 90, 180);
                self.line(&[(-22, -18), (-22, -26), (-10, -26), (-8, -12)]);
                self.line(&[(18, 22), (26, 22), (26, 10), (12, 8)]);
            }
            Glyph::Messages => {
                self.block(-30, -26, 60, 44, 16);
                self.line(&[(-16, 16), (-20, 28), (-4, 17)]);
                for x in [-14, 0, 14] {
                    self.dot((x, -4), 4, hole);
                }
            }
            Glyph::Music => {
                self.line(&[(-10, 18), (-10, -18), (22, -26), (22, 10)]);
                self.dot((-17, 19), 10, self.paint);
                self.dot((15, 11), 10, self.paint);
            }
            Glyph::Calendar => {
                self.block(-28, -22, 56, 50, 9);
                self.filled(-22, -8, 44, 30, 3, hole);
                self.line(&[(-13, -28), (-13, -18)]);
                self.line(&[(13, -28), (13, -18)]);
                for (x, y) in [(-11, 2), (0, 2), (11, 2), (-11, 13), (0, 13)] {
                    self.dot((x, y), 4, self.paint);
                }
            }
            Glyph::Files => {
                self.block(-30, -24, 28, 18, 6);
                self.block(-30, -15, 60, 40, 8);
            }
            Glyph::Photos => {
                self.ring((0, 0), 28);
                self.dot((9, -10), 6, self.paint);
                self.line(&[(-23, 14), (-8, -4), (3, 10), (11, 2), (23, 15)]);
            }
            Glyph::Clock => {
                self.ring((0, 0), 28);
                self.line(&[(0, -16), (0, 0), (13, 8)]);
            }
            Glyph::Calculator => {
                self.line(&[(-22, -14), (-6, -14)]);
                self.line(&[(-14, -22), (-14, -6)]);
                self.line(&[(8, -14), (24, -14)]);
                self.line(&[(-20, 10), (-8, 22)]);
                self.line(&[(-8, 10), (-20, 22)]);
                self.line(&[(8, 11), (24, 11)]);
                self.line(&[(8, 21), (24, 21)]);
            }
            Glyph::Notes => {
                self.block(-22, -28, 44, 56, 8);
                for (y, end) in [(-12, 12), (0, 12), (12, 4)] {
                    self.filled(-12, y - 2, end + 12, 5, 2, hole);
                }
            }
            Glyph::Maps => {
                self.arc((0, -8), 19, 140, 400);
                self.line(&[(-15, 4), (0, 28), (15, 4)]);
                self.dot((0, -8), 7, self.paint);
            }
            Glyph::Weather => {
                self.dot((0, 0), 13, self.paint);
                for (x, y) in [(0, 1), (1, 0), (0, -1), (-1, 0)] {
                    self.line(&[(x * 21, y * 21), (x * 28, y * 28)]);
                }
                for (x, y) in [(1, 1), (1, -1), (-1, 1), (-1, -1)] {
                    self.line(&[(x * 15, y * 15), (x * 20, y * 20)]);
                }
            }
            Glyph::Tasks => {
                self.ring((0, 0), 28);
                self.line(&[(-12, 1), (-3, 10), (14, -9)]);
            }
            Glyph::Terminal => {
                self.line(&[(-24, -16), (-8, 0), (-24, 16)]);
                self.line(&[(2, 18), (24, 18)]);
            }
            Glyph::Packages => {
                self.line(&[
                    (0, -28),
                    (26, -14),
                    (26, 14),
                    (0, 28),
                    (-26, 14),
                    (-26, -14),
                    (0, -28),
                ]);
                self.line(&[(-26, -14), (0, 0), (26, -14)]);
                self.line(&[(0, 0), (0, 28)]);
            }
            Glyph::Recorder => {
                for (x, half) in [(-24, 6), (-12, 18), (0, 28), (12, 14), (24, 8)] {
                    self.line(&[(x, -half), (x, half)]);
                }
            }
            Glyph::Monitor => {
                self.line(&[(-30, 4), (-16, 4), (-7, -20), (6, 22), (15, -4), (30, -4)]);
            }
            Glyph::Network => {
                self.dot((0, 18), 6, self.paint);
                self.arc((0, 20), 18, 225, 315);
                self.arc((0, 20), 33, 225, 315);
            }
            Glyph::Themes => {
                self.ring((0, 0), 28);
                for at in [(-11, -9), (8, -13), (14, 6)] {
                    self.dot(at, 6, self.paint);
                }
                self.dot((-6, 13), 9, self.paint);
            }
            Glyph::Vault => {
                self.line(&[
                    (0, -29),
                    (24, -19),
                    (20, 12),
                    (0, 29),
                    (-20, 12),
                    (-24, -19),
                    (0, -29),
                ]);
                self.line(&[(-10, 0), (-2, 8), (12, -8)]);
            }
        }
    }
}
