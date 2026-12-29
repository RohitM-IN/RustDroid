//! Controls an application that draws for itself can use too.

use crate::{Canvas, Fonts, Rect, Theme};
use rd_ui::skin::Brush;

/// A track filled `done` out of 1000 in `colour`, with a knob of radius `knob`, if any, as the
/// theme's look paints it.
pub fn slider_on(
    canvas: &mut Canvas,
    fonts: &Fonts,
    theme: Theme,
    area: Rect,
    done: u32,
    colour: u32,
    knob: u32,
) {
    let mut brush = Brush {
        canvas,
        fonts,
        theme,
    };
    theme.look.skin().bar(&mut brush, area, done, colour, knob);
}

/// How far along a track `x` is, out of 1000.
pub fn along(track: Rect, x: i32) -> u32 {
    let from = (x.max(0) as u32).saturating_sub(track.x).min(track.width);
    from * 1000 / track.width.max(1)
}
