//! What each part of a page looks like.

use super::item::item;
use super::text::Line;
use super::text::line;
use super::text::paragraph;
use crate::Rect;
use crate::design::Block;
use crate::design::TextStyle;
use crate::design::Units;
use crate::wrap;
use rd_ui::skin::Brush;

/// Draws one block into `area` of whatever `brush` paints on.
pub(super) fn block<M>(
    brush: &mut Brush,
    units: Units,
    area: Rect,
    part: &Block<M>,
    said: &[String],
    focused: bool,
    pressed: bool,
) {
    let theme = brush.theme;
    let skin = theme.look.skin();
    let px = |u| units.px(u);
    let quiet = |text, style, centred| Line {
        text,
        style,
        strong: false,
        colour: theme.muted,
        centred,
    };
    match part {
        Block::Header(text) => {
            line(brush, units, area, quiet(text, TextStyle::Caption, false));
        }
        Block::Note(_) => {
            paragraph(brush, units, area, said, 20, |text| {
                quiet(text, TextStyle::Caption, false)
            });
        }
        Block::Text(_) => {
            let inside = Rect::new(area.x + px(4), area.y, area.width - px(8), area.height);
            paragraph(brush, units, inside, said, 24, |text| Line {
                text,
                style: TextStyle::Body,
                strong: false,
                colour: theme.text,
                centred: false,
            });
        }
        Block::Item(row) => item(brush, skin, units, area, row, said, pressed),
        Block::Gap => {}
        Block::Button { label, tone, .. } => {
            skin.button(brush, area, label, *tone);
            if pressed {
                skin.pressed(brush, area);
            }
        }
        Block::Input { value, hint, .. } => {
            skin.field(brush, area, value, hint, focused);
        }
        Block::Editor { value, .. } => {
            skin.card(brush, area);
            let font = &brush.fonts.regular;
            let size = units.text(skin.design().body);
            let step = px(24);
            let lines = wrap(value, area.width.saturating_sub(px(32)), |l| {
                font.width(l, size)
            });
            // The end, where the typing is.
            let room = (area.height.saturating_sub(px(24)) / step).max(1) as usize;
            let shown = &lines[lines.len().saturating_sub(room)..];
            let (x, top) = (area.x + px(16), area.y + px(12));
            for (y, text) in (top..).step_by(step as usize).zip(shown) {
                brush.canvas.text(font, text, x, y, size, theme.text);
            }
            if focused {
                let last = shown.last().map_or("", String::as_str);
                let y = top + (shown.len() as u32).saturating_sub(1) * step;
                let after = x + font.width(last, size) + 2;
                skin.cursor(brush, after, y);
            }
        }
        Block::Progress(done) => skin.bar(brush, area, *done, theme.accent, 0),
        Block::Empty { title, .. } => {
            let middle = area.y + area.height / 3;
            let top = Rect::new(area.x, middle, area.width, px(32));
            line(brush, units, top, quiet(title, TextStyle::Subtitle, true));
            let under = Rect::new(area.x, middle + px(36), area.width, px(24));
            paragraph(brush, units, under, said, 20, |text| {
                quiet(text, TextStyle::Caption, true)
            });
        }
    }
}
