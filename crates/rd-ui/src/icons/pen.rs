//! Draws the strokes a symbol is made of.

use super::pack::Shape;
use crate::Canvas;
use crate::Ink;
use crate::Rect;
use crate::theme::contrast_ratio;

/// A colour of a symbol's own this far from the tile can be made out.
const FAINT: f32 = 2.0;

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

    /// A place given in tenths of a unit.
    fn fine(&self, (x, y): (i32, i32)) -> (f32, f32) {
        (
            self.middle.0 + x as f32 / 10.0 * self.scale,
            self.middle.1 + y as f32 / 10.0 * self.scale,
        )
    }

    fn stroke(&mut self, points: &[(i32, i32)], width: i32, colour: u32) {
        let half = (width as f32 / 20.0 * self.scale).max(0.75);
        let places: Vec<_> = points.iter().map(|&p| self.fine(p)).collect();
        // A disc at each point and a bar between each two, all turning the same way, so that
        // where they overlap is filled once.
        let mut parts: Vec<Vec<(f32, f32)>> = places
            .iter()
            .map(|&(x, y)| {
                (0..16u8)
                    .map(|step| {
                        let turn = f32::from(step) / 16.0 * std::f32::consts::TAU;
                        (x + half * turn.cos(), y + half * turn.sin())
                    })
                    .collect()
            })
            .collect();
        for pair in places.windows(2) {
            let [(x0, y0), (x1, y1)] = [pair[0], pair[1]];
            let length = (x1 - x0).hypot(y1 - y0);
            if length > 0.0 {
                let (dx, dy) = ((y0 - y1) / length * half, (x1 - x0) / length * half);
                parts.push(vec![
                    (x0 - dx, y0 - dy),
                    (x1 - dx, y1 - dy),
                    (x1 + dx, y1 + dy),
                    (x0 + dx, y0 + dy),
                ]);
            }
        }
        self.canvas.polygon(&parts, false, colour);
    }

    fn shape(&mut self, shape: &Shape) {
        let colour = |hole: bool| if hole { self.under } else { self.paint };
        match shape {
            Shape::Fill {
                contours,
                even_odd,
                colour: own,
            } => {
                let places: Vec<Vec<_>> = contours
                    .iter()
                    .map(|c| c.iter().map(|&p| self.fine(p)).collect())
                    .collect();
                let paint = own.unwrap_or(self.paint);
                self.canvas.polygon(&places, *even_odd, paint);
            }
            Shape::Stroke {
                points,
                width,
                colour: own,
            } => {
                let paint = own.unwrap_or(self.paint);
                self.stroke(points, *width, paint);
            }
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
        let own = |shape: &Shape| match shape {
            Shape::Fill { colour, .. } | Shape::Stroke { colour, .. } => *colour,
            _ => None,
        };
        // A symbol none of which can be made out is drawn in the ink, which can.
        let seen = shapes
            .iter()
            .any(|shape| own(shape).is_none_or(|c| contrast_ratio(c, self.under) >= FAINT));
        for shape in shapes {
            if seen {
                self.shape(shape);
            } else {
                self.shape(&shape.inked());
            }
        }
    }
}
