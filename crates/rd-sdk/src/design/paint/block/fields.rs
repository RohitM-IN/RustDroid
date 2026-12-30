//! A line to type into.

use super::State;
use crate::Rect;
use crate::design::edit;
use rd_ui::skin::Brush;

const DOT: char = '•';

/// Draws the field. A secret shows as dots, so the cursor and selection are moved to the same
/// places among them.
pub(super) fn input(
    brush: &mut Brush,
    area: Rect,
    value: &str,
    hint: &str,
    secret: bool,
    state: State<'_>,
) {
    let place = |at: usize| {
        let at = edit::boundary(value, at);
        if secret {
            value[..at].chars().count() * DOT.len_utf8()
        } else {
            at
        }
    };
    let dots;
    let shown = if secret {
        dots = DOT.to_string().repeat(value.chars().count());
        &dots
    } else {
        value
    };
    let caret = place(state.caret.unwrap_or(value.len()));
    let picked = state
        .picked
        .map_or(0..0, |(from, to)| place(from)..place(to));
    let skin = brush.theme.look.skin();
    skin.field_at(
        brush,
        area,
        shown,
        hint,
        state.focused.then_some(caret),
        picked,
    );
}
