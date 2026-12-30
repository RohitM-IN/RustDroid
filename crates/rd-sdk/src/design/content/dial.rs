//! A time of day chosen from two faces, one of hours and one of minutes.

use crate::design::parts::{Drawing, Paint, Point};
use crate::design::{Height, Page, TextStyle};
use rd_ui::{Ink, Rect};
use std::f32::consts::TAU;
use std::rc::Rc;

/// The inner ring begins this far out, of the radius.
const INNER: f32 = 0.66;

/// Which of twelve places round a face a point is at, from the top, and whether it is nearer
/// the middle than the edge.
fn place(point: Point) -> (u32, bool) {
    let dx = point.x as f32 - point.width as f32 / 2.0;
    let dy = point.y as f32 - point.height as f32 / 2.0;
    let turn = dx.atan2(-dy).rem_euclid(TAU) / TAU;
    let radius = point.width.min(point.height) as f32 / 2.0;
    let inner = dx.hypot(dy) < radius * INNER;
    ((turn * 12.0).round() as u32 % 12, inner)
}

/// A face with its `rings` of twelve labels, the `chosen` one marked with a hand.
fn face(paint: Paint<'_>, rings: &[[u32; 12]], chosen: u32) {
    let Paint {
        canvas,
        fonts,
        theme,
        area,
        units,
    } = paint;
    let (x, y) = (area.width / 2, area.height / 2);
    let radius = area.width.min(area.height) / 2;
    // The card's colour shows through, as it does on a card.
    let disc = Rect::new(x - radius, y - radius, 2 * radius, 2 * radius);
    canvas.round(disc, radius as f32, theme.card, theme.card_alpha);
    let size = units.text(theme.look.skin().design().size(TextStyle::Caption));
    let (width, height) = canvas.size();
    let mut ink = Ink::new(width, height);
    for (ring, labels) in rings.iter().enumerate() {
        let out = radius as f32 * if ring == 0 { 0.82 } else { 0.5 };
        for (at, &label) in (0u32..).zip(labels) {
            let (sin, cos) = (at as f32 / 12.0 * TAU).sin_cos();
            let (cx, cy) = (x as f32 + sin * out, y as f32 - cos * out);
            let on = label == chosen;
            if on {
                let to = (cx as i32, cy as i32);
                let thick = units.px(1).max(1);
                canvas.line(&mut ink, (x as i32, y as i32), to, thick, theme.accent);
                canvas.circle(cx as u32, cy as u32, units.px(13), theme.accent);
            }
            let text = format!("{label:02}");
            let left = (cx as u32).saturating_sub(fonts.regular.width(&text, size) / 2);
            let top = (cy as u32).saturating_sub((size * 0.6) as u32);
            let colour = if on { theme.on_accent } else { theme.text };
            canvas.text(&fonts.regular, &text, left, top, size, colour);
        }
    }
}

fn hours() -> [[u32; 12]; 2] {
    [0, 12].map(|from| std::array::from_fn(|at| from + at as u32))
}

fn fives() -> [[u32; 12]; 1] {
    [std::array::from_fn(|at| at as u32 * 5)]
}

impl<M: 'static> Page<M> {
    /// Two faces side by side to choose a time from: the hours, and the minutes in fives.
    /// `minutes` count from midnight, and `set` is given what a touch makes of them.
    pub fn dial(self, minutes: u32, set: impl Fn(u32) -> M + 'static) -> Self {
        let (hour, minute) = (minutes / 60 % 24, minutes % 60);
        let set = Rc::new(set);
        let also = set.clone();
        let hours = Drawing::new(Height::Units(176), move |paint| {
            face(paint, &hours(), hour);
        })
        .key(u64::from(hour))
        .tap(move |point| {
            let (at, inner) = place(point);
            set((at + 12 * u32::from(inner)) * 60 + minute)
        });
        let minutes = Drawing::new(Height::Units(176), move |paint| {
            face(paint, &fives(), minute);
        })
        // Told apart from the hours' face, which is kept by its key.
        .key(100 + u64::from(minute))
        .tap(move |point| also(hour * 60 + place(point).0 * 5));
        self.row(|row| row.drawing(hours).drawing(minutes))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_touch_finds_its_hour() {
        let at = |x, y| {
            place(Point {
                x,
                y,
                width: 200,
                height: 200,
            })
        };
        assert_eq!(at(100, 5), (0, false));
        assert_eq!(at(195, 100), (3, false));
        assert_eq!(at(100, 140), (6, true));
    }
}
