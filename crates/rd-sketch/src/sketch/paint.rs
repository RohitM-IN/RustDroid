//! Painting the strokes: on the screen at whatever size there is room for, and on their own.

use super::*;
use rd_sdk::sizedf;
use rd_ui::{Canvas, Ink, screen_size};

/// The paper as large as it goes in a space, in the middle of it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fit {
    scale: f32,
    left: u32,
    top: u32,
}

impl Fit {
    pub fn new(width: u32, height: u32) -> Self {
        let sheet = paper();
        let scale = (width as f32 / sheet.width as f32).min(height as f32 / sheet.height as f32);
        let spare = |room: u32, of: u32| room.saturating_sub((of as f32 * scale) as u32) / 2;
        Self {
            scale,
            left: spare(width, sheet.width),
            top: spare(height, sheet.height),
        }
    }

    /// Where the paper is in the space.
    pub fn area(&self) -> Rect {
        let sheet = paper();
        let size = |of: u32| (of as f32 * self.scale) as u32;
        Rect::new(self.left, self.top, size(sheet.width), size(sheet.height))
    }

    pub fn holds(&self, (x, y): (i32, i32)) -> bool {
        self.area().contains(x, y)
    }

    /// Where a point of the paper is in the space.
    pub fn on_screen(&self, (x, y): (i32, i32)) -> (i32, i32) {
        let to = |v: i32, from: u32, start: u32| {
            start as i32 + ((v - from as i32) as f32 * self.scale).round() as i32
        };
        (to(x, paper().x, self.left), to(y, paper().y, self.top))
    }

    /// The point of the paper under a point of the space.
    pub fn on_paper(&self, (x, y): (i32, i32)) -> (i32, i32) {
        let back = |v: i32, start: u32, from: u32| {
            from as i32 + ((v - start as i32) as f32 / self.scale).round() as i32
        };
        (back(x, self.left, paper().x), back(y, self.top, paper().y))
    }

    fn width(&self, radius: u32) -> u32 {
        ((radius as f32 * self.scale).round() as u32).max(1)
    }
}

/// The points of a stroke from the one at `from`, joined to the one before it.
fn line(canvas: &mut Canvas, ink: &mut Ink, fit: Fit, stroke: &Stroke, from: usize) {
    let mut last = fit.on_screen(stroke.points[from.saturating_sub(1)]);
    for &point in &stroke.points[from..] {
        let to = fit.on_screen(point);
        canvas.line(ink, last, to, fit.width(stroke.radius), stroke.colour);
        last = to;
    }
}

fn blank(canvas: &mut Canvas, fit: Fit) {
    let radius = sizedf(36.0) * fit.scale;
    canvas.round(fit.area(), radius, PAPER_COLOUR, 255);
}

/// The paper as last painted, so that a stroke being drawn only adds what is new.
#[derive(Default)]
pub struct Sheet {
    kept: Option<Kept>,
}

struct Kept {
    picture: Canvas,
    ink: Ink,
    edition: u32,
    /// How many strokes are painted, and how many points of the last.
    painted: (usize, usize),
}

impl Sheet {
    /// Paints the drawing on a canvas of the space there is for it.
    pub fn show(&mut self, drawing: &Drawing, canvas: &mut Canvas) {
        let (width, height) = canvas.size();
        let fit = Fit::new(width, height);
        let stale = self.kept.as_ref().is_none_or(|kept| {
            kept.picture.size() != (width, height) || kept.edition != drawing.edition
        });
        if stale {
            // Outside the paper it is what was there.
            let mut picture = canvas.clone();
            blank(&mut picture, fit);
            self.kept = Some(Kept {
                picture,
                ink: Ink::new(width, height),
                edition: drawing.edition,
                painted: (0, 0),
            });
        }
        let Some(kept) = &mut self.kept else {
            return;
        };
        let (strokes, points) = kept.painted;
        for (at, stroke) in drawing
            .strokes
            .iter()
            .enumerate()
            .skip(strokes.saturating_sub(1))
        {
            let from = if at + 1 == strokes { points } else { 0 };
            if from == 0 {
                kept.ink.clear();
            }
            line(&mut kept.picture, &mut kept.ink, fit, stroke, from);
        }
        let last = drawing.strokes.last().map_or(0, |s| s.points.len());
        kept.painted = (drawing.strokes.len(), last);
        canvas.clone_from(&kept.picture);
    }
}

/// A drawing small, on a canvas of the space there is for it.
pub fn paint_small(strokes: &[Stroke], canvas: &mut Canvas) {
    let (width, height) = canvas.size();
    let fit = Fit::new(width, height);
    blank(canvas, fit);
    let mut ink = Ink::new(width, height);
    for stroke in strokes {
        ink.clear();
        line(canvas, &mut ink, fit, stroke, 0);
    }
}

/// The drawing alone, at the size of the paper.
pub fn on_its_own(drawing: &[Stroke]) -> Canvas {
    let mut canvas = Canvas::new(screen_size().0, screen_size().1);
    let mut ink = Ink::new(screen_size().0, screen_size().1);
    canvas.fill(paper(), PAPER_COLOUR);
    for stroke in drawing {
        ink.clear();
        let mut from = stroke.points[0];
        for &to in &stroke.points {
            canvas.line(&mut ink, from, to, stroke.radius, stroke.colour);
            from = to;
        }
    }
    canvas
}
