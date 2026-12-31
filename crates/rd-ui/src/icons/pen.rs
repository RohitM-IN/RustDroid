//! Draws the strokes a symbol is made of.

use super::pack::Shape;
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
    fn path(&mut self, points: impl Iterator<Item = (i32, i32)>, width: i32) {
        let width = self.length(width).max(2);
        self.ink.clear();
        let mut from = None;
        for to in points {
            if let Some(from) = from.replace(to) {
                self.canvas.line(&mut self.ink, from, to, width, self.paint);
            }
        }
    }

    fn dot(&mut self, (x, y): (i32, i32), radius: i32, colour: u32) {
        let (x, y) = self.at((x as f32, y as f32));
        let radius = self.length(radius);
        self.canvas
            .circle(x.max(0) as u32, y.max(0) as u32, radius, colour);
    }

    fn shape(&mut self, shape: &Shape) {
        let colour = |hole: bool| if hole { self.under } else { self.paint };
        match shape {
            Shape::Line { points, width } => {
                let places: Vec<_> = points
                    .iter()
                    .map(|&(x, y)| self.at((x as f32, y as f32)))
                    .collect();
                self.path(places.into_iter(), *width);
            }
            &Shape::Arc {
                centre: (x, y),
                radius,
                from,
                to,
                width,
            } => {
                let places: Vec<_> = (0..=48)
                    .map(|step| {
                        let turn =
                            (from as f32 + (to - from) as f32 * step as f32 / 48.0).to_radians();
                        let (sin, cos) = turn.sin_cos();
                        let radius = radius as f32;
                        self.at((x as f32 + cos * radius, y as f32 + sin * radius))
                    })
                    .collect();
                self.path(places.into_iter(), width);
            }
            // As wide as a line; what goes inside is drawn after it.
            &Shape::Ring { centre, radius } => {
                self.dot(centre, radius + 4, self.paint);
                self.dot(centre, radius - 4, self.under);
            }
            &Shape::Box {
                at: (x, y),
                size: (width, height),
                round,
                hole,
            } => {
                let (left, top) = self.at((x as f32, y as f32));
                let rect = Rect::new(
                    left.max(0) as u32,
                    top.max(0) as u32,
                    self.length(width),
                    self.length(height),
                );
                let colour = colour(hole);
                self.canvas
                    .round(rect, round as f32 * self.scale, colour, 255);
            }
            &Shape::Dot {
                centre,
                radius,
                hole,
            } => {
                let colour = colour(hole);
                self.dot(centre, radius, colour);
            }
        }
    }

    pub(super) fn draw(&mut self, shapes: &[Shape]) {
        for shape in shapes {
            self.shape(shape);
        }
    }
}
