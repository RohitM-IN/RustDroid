//! Many lines to type into: the lines that show, what is selected of them and the cursor.

use super::State;
use crate::Rect;
use crate::design::Units;
use crate::design::edit::{self, Lines};
use rd_ui::skin::Brush;
use std::ops::Range;

/// Where the lines of an editor are drawn.
struct Page {
    left: u32,
    top: u32,
    /// From one line to the next.
    step: u32,
    size: f32,
}

pub(super) fn editor(brush: &mut Brush, units: Units, area: Rect, value: &str, state: State<'_>) {
    let theme = brush.theme;
    let skin = theme.look.skin();
    skin.card(brush, area);
    let Some(lines) = state.lines else {
        return;
    };
    let page = Page {
        left: area.x + units.px(16),
        top: area.y + units.px(12),
        step: units.px(24),
        size: units.text(skin.design().body),
    };
    let room = (area.height.saturating_sub(units.px(24)) / page.step).max(1) as usize;
    let shown = lines.all.iter().skip(lines.first).take(room);
    for (y, range) in (page.top..).step_by(page.step as usize).zip(shown) {
        if let Some(picked) = state.picked {
            selection(brush, units, &page, y, value, range, picked);
        }
        let text = &value[range.clone()];
        let font = &brush.fonts.regular;
        brush
            .canvas
            .text(font, text, page.left, y, page.size, theme.text);
    }
    if state.focused {
        cursor(brush, &page, value, lines, state.caret);
    }
}

/// Marks what of the line at `y` is selected, with a handle at each end of the selection that
/// is on it.
fn selection(
    brush: &mut Brush,
    units: Units,
    page: &Page,
    y: u32,
    value: &str,
    line: &Range<usize>,
    picked: (usize, usize),
) {
    let within = |at: usize| edit::boundary(value, at.clamp(line.start, line.end));
    let (from, to) = (within(picked.0), within(picked.1));
    if to <= from {
        return;
    }
    let accent = brush.theme.accent;
    let font = &brush.fonts.regular;
    let left = page.left + font.width(&value[line.start..from], page.size);
    let wide = font.width(&value[from..to], page.size);
    let mark = Rect::new(left, y, wide, page.step);
    brush.canvas.round(mark, 0.0, accent, 90);
    for (end, x) in [(picked.0, left), (picked.1, left + wide)] {
        if (line.start..=line.end).contains(&end) {
            brush.canvas.circle(x, y + page.step, units.px(4), accent);
        }
    }
}

fn cursor(brush: &mut Brush, page: &Page, value: &str, lines: &Lines, caret: Option<usize>) {
    let caret = caret.map_or(value.len(), |c| edit::boundary(value, c));
    let start = lines.all[lines.at].start;
    let y = page.top + (lines.at - lines.first) as u32 * page.step;
    let font = &brush.fonts.regular;
    let after = page.left + font.width(&value[start..caret], page.size) + 2;
    brush.theme.look.skin().cursor(brush, after, y);
}
