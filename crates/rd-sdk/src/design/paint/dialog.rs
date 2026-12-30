//! What a question over a page looks like.

use super::text::{Line, line};
use crate::design::edit;
/// Where the cursor was put, and what is selected.
pub(super) type Cursor = (Option<usize>, Option<(usize, usize)>);
use crate::design::layout::DialogAt;
use crate::design::{Dialog, TextStyle, Tone, Units};
use rd_ui::skin::Brush;

pub(super) fn dialog<M>(
    brush: &mut Brush,
    units: Units,
    dialog: &Dialog<M>,
    at: &DialogAt,
    cursor: Option<Cursor>,
) {
    let theme = brush.theme;
    let skin = theme.look.skin();
    skin.dim(brush, at.panel);
    skin.panel(brush, at.panel);
    let title = Line {
        text: &dialog.title,
        style: TextStyle::Heading,
        strong: true,
        colour: theme.text,
        centred: false,
    };
    line(brush, units, at.title, title);
    for (area, text) in &at.text {
        let words = Line {
            text,
            style: TextStyle::Detail,
            strong: false,
            colour: theme.muted,
            centred: false,
        };
        line(brush, units, *area, words);
    }
    if let (Some(done), Some(area)) = (dialog.progress, at.progress) {
        skin.bar(brush, area, done, theme.accent, 0);
    }
    if let (Some((value, hint, _)), Some(area)) = (&dialog.input, at.input) {
        let place = |at: usize| edit::boundary(value, at);
        let caret = cursor.map(|(caret, _)| caret.map_or(value.len(), place));
        let picked = cursor.and_then(|(_, picked)| picked);
        let picked = picked.map_or(0..0, |(from, to)| place(from)..place(to));
        skin.field_at(brush, area, value, hint, caret, picked);
    }
    skin.button(brush, at.cancel, &dialog.cancel.0, Tone::Quiet);
    for (area, (label, _, tone)) in at.choices.iter().zip(&dialog.choices) {
        skin.button(brush, *area, label, *tone);
    }
}
