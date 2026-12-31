//! The large figures and the wheels, which Clock draws itself.

use crate::Message;
use crate::wheels::Wheel;
use rd_sdk::design::{Drawing, Height, Paint};

/// How bright a run of the figures is.
#[derive(Clone, Copy)]
pub(super) enum Ink {
    Text,
    /// Not reached yet.
    Faint,
    Accent,
}

/// One line of runs, centred: each with its size in units.
pub(super) type Line = Vec<(String, f32, Ink)>;

fn line(paint: &mut Paint<'_>, runs: &[(String, f32, Ink)], top: u32) {
    let units = paint.units;
    let font = &paint.fonts.semibold;
    let widths: Vec<u32> = runs
        .iter()
        .map(|(text, size, _)| font.width(text, units.text(*size)))
        .collect();
    let tallest = runs.iter().map(|r| r.1).fold(0.0, f32::max);
    let mut x = paint.area.width.saturating_sub(widths.iter().sum()) / 2;
    for ((text, size, ink), width) in runs.iter().zip(widths) {
        let colour = match ink {
            Ink::Text => paint.theme.text,
            Ink::Faint => paint.theme.muted,
            Ink::Accent => paint.theme.accent,
        };
        // Smaller runs stand on the same line as the large.
        let down = units.text((tallest - size) * 0.95) as u32;
        paint
            .canvas
            .text(font, text, x, top + down, units.text(*size), colour);
        x += width;
    }
}

/// Lines in the middle of a box `height` units tall.
pub(super) fn figures(height: u32, lines: Vec<Line>) -> Drawing<Message> {
    Drawing::new(Height::Units(height), move |mut paint| {
        let units = paint.units;
        let tall = |runs: &Line| {
            let largest = runs.iter().map(|r| r.1).fold(0.0, f32::max);
            units.px((largest * 1.3) as u32)
        };
        let all: u32 = lines.iter().map(tall).sum();
        let mut top = paint.area.height.saturating_sub(all) / 2;
        for runs in &lines {
            line(&mut paint, runs, top);
            top += tall(runs);
        }
    })
}

/// How tall a wheel is, in units, and each of its rows.
const TALL: u32 = 250;
const ROW: u32 = 50;

/// A wheel showing its value between those before and after, each as `show` writes it, with
/// `unit` beside it. A tap above or below the middle steps it, and a finger rolls it.
pub(super) fn wheel(
    at: usize,
    wheel: Wheel,
    show: fn(u32) -> String,
    unit: &'static str,
    roll: fn(i32) -> Message,
) -> Drawing<Message> {
    Drawing::new(Height::Units(TALL), move |paint| {
        let units = paint.units;
        let font = &paint.fonts.semibold;
        let middle = paint.area.height / 2;
        // A wheel of two does not go round: the other is above or below.
        let few = wheel.size < 3;
        let rows = if few {
            let value = wheel.value as i32;
            -value..=wheel.size as i32 - 1 - value
        } else {
            -2..=2
        };
        for away in rows {
            let (size, colour) = match away.abs() {
                0 => (44.0, paint.theme.text),
                1 => (30.0, paint.theme.muted),
                _ => (20.0, paint.theme.muted),
            };
            let size = units.text(size);
            let text = show(wheel.away(away));
            let x = paint.area.width.saturating_sub(font.width(&text, size)) / 2;
            let row = units.px(ROW) as i32;
            let y = middle as i32 + away * row - (size * 0.6) as i32;
            paint
                .canvas
                .text(font, &text, x, y.max(0) as u32, size, colour);
        }
        if !unit.is_empty() {
            let size = units.text(16.0);
            let x = paint.area.width / 2 + units.px(32);
            let y = middle.saturating_sub((size * 0.4) as u32);
            paint.canvas.text(font, unit, x, y, size, paint.theme.muted);
        }
    })
    .tap(move |point| {
        let above = point.y < point.height as i32 / 2;
        Message::Step(at, if above { -1 } else { 1 })
    })
    .drag(roll)
}

pub(super) fn two_digits(value: u32) -> String {
    format!("{value:02}")
}
