//! Text as pages place it.

use crate::Font;
use crate::Rect;
use crate::design::TextStyle;
use crate::design::Units;
use rd_ui::skin::Brush;

pub(super) fn cut(font: &Font, text: &str, size: f32, width: u32) -> String {
    if font.width(text, size) <= width {
        return text.into();
    }
    let mut cut = text.to_owned();
    while cut.pop().is_some() && font.width(&format!("{cut}…"), size) > width {}
    format!("{cut}…")
}

/// One piece of text in `area`: from its left or in its middle, halfway down.
pub(super) struct Line<'a> {
    pub(super) text: &'a str,
    pub(super) style: TextStyle,
    pub(super) strong: bool,
    pub(super) colour: u32,
    pub(super) centred: bool,
}

pub(super) fn line(brush: &mut Brush, units: Units, area: Rect, line: Line) {
    let font = if line.strong {
        &brush.fonts.semibold
    } else {
        &brush.fonts.regular
    };
    let skin = brush.theme.look.skin();
    let size = units.text(skin.design().size(line.style));
    let text = cut(font, line.text, size, area.width);
    let spare = area.width.saturating_sub(font.width(&text, size));
    let x = area.x + if line.centred { spare / 2 } else { 0 };
    let y = area.y + area.height.saturating_sub((size * 1.2) as u32) / 2;
    brush.canvas.text(font, &text, x, y, size, line.colour);
}

/// Lines one below another, `step` units apart, from the top of `area`.
pub(super) fn paragraph<'a>(
    brush: &mut Brush,
    units: Units,
    area: Rect,
    lines: &'a [String],
    step: u32,
    of: impl Fn(&'a str) -> Line<'a>,
) {
    let step = units.px(step);
    for (at, text) in (0u32..).zip(lines) {
        let one = Rect::new(area.x, area.y + at * step, area.width, step);
        line(brush, units, one, of(text));
    }
}
