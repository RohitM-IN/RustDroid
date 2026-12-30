//! Large lines of figures, as a clock's.

use crate::Rect;
use crate::design::block::Figure;
use crate::design::{Align, Units};
use rd_ui::skin::Brush;

/// Lines one below another, halfway down, each made smaller if it is too wide.
pub(super) fn figures(
    brush: &mut Brush,
    units: Units,
    area: Rect,
    lines: &[Figure],
    align: Align,
    card: bool,
) {
    let theme = brush.theme;
    let skin = theme.look.skin();
    if card {
        skin.card(brush, area);
    }
    let font = &brush.fonts.semibold;
    let room = area.width.saturating_sub(units.px(32));
    // Each line's text size and height.
    let sized: Vec<(f32, u32)> = lines
        .iter()
        .map(|line| {
            let mut size = units.text(skin.design().size(line.style));
            let wide = font.width(&line.text, size);
            if wide > room && wide > 0 {
                size *= room as f32 / wide as f32;
            }
            (size, (size * 1.25) as u32)
        })
        .collect();
    let tall: u32 = sized.iter().map(|s| s.1).sum();
    let mut y = area.y + area.height.saturating_sub(tall) / 2;
    for (line, (size, height)) in lines.iter().zip(sized) {
        let spare = area.width.saturating_sub(font.width(&line.text, size));
        let x = area.x
            + match align {
                Align::Start => units.px(16).min(spare),
                Align::Middle => spare / 2,
                Align::End => spare.saturating_sub(units.px(16)),
            };
        let colour = if line.muted { theme.muted } else { theme.text };
        brush.canvas.text(font, &line.text, x, y, size, colour);
        y += height;
    }
}
