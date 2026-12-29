//! Controls an application that draws for itself can use too.

use crate::{Canvas, Rect, Theme};

/// A track filled `done` out of 1000 in `colour`, with a knob of radius `knob`, if any.
pub fn slider_on(canvas: &mut Canvas, theme: Theme, area: Rect, done: u32, colour: u32, knob: u32) {
    let filled = area.width * done.min(1000) / 1000;
    let radius = area.height as f32 / 2.0;
    canvas.round(area, radius, theme.text, 40);
    if filled > 0 {
        let part = Rect::new(area.x, area.y, filled.max(area.height), area.height);
        canvas.round(part, radius, colour, 255);
    }
    if knob > 0 {
        canvas.circle(area.x + filled, area.y + area.height / 2, knob, colour);
    }
}

/// How far along a track `x` is, out of 1000.
pub fn along(track: Rect, x: i32) -> u32 {
    let from = (x.max(0) as u32).saturating_sub(track.x).min(track.width);
    from * 1000 / track.width.max(1)
}
