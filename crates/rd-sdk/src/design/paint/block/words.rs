//! Labels, paragraphs of many styles and what an empty page says.

use super::State;
use crate::Rect;
use crate::design::block::Label;
use crate::design::paint::text::{Line, line, paragraph};
use crate::design::{Piece, TextStyle, Units};
use rd_ui::skin::Brush;

pub(super) fn label(brush: &mut Brush, units: Units, area: Rect, label: &Label, said: &[String]) {
    let theme = brush.theme;
    let of = |text| Line {
        text,
        style: label.style,
        strong: false,
        colour: if label.muted { theme.muted } else { theme.text },
        centred: false,
    };
    let inset = units.px(label.inset);
    let inside = Rect::new(
        area.x + inset,
        area.y,
        area.width.saturating_sub(inset * 2),
        area.height,
    );
    match label.step {
        Some(step) => paragraph(brush, units, inside, said, step, of),
        None => line(brush, units, inside, of(&label.text)),
    }
}

/// Each run of the paragraph, where the layout put it, in the style of its piece.
pub(super) fn rich<M>(
    brush: &mut Brush,
    units: Units,
    area: Rect,
    all: &[Piece<M>],
    state: State<'_>,
) {
    let theme = brush.theme;
    for ((run, text), &piece) in state.chips.iter().zip(state.said).zip(state.pieces) {
        let part = &all[piece];
        let at = Rect::new(area.x + run.x, area.y + run.y, run.width, run.height);
        if let Some(picture) = &part.picture {
            picture.0.draw(brush.canvas, at);
            continue;
        }
        let colour = if part.tap.is_some() {
            theme.accent
        } else if part.muted {
            theme.muted
        } else {
            theme.text
        };
        let words = Line {
            text: text.trim_end(),
            style: TextStyle::Body,
            strong: part.strong,
            colour,
            centred: false,
        };
        line(brush, units, at, words);
    }
}

pub(super) fn empty(brush: &mut Brush, units: Units, area: Rect, title: &str, said: &[String]) {
    let muted = brush.theme.muted;
    let quiet = |text, style| Line {
        text,
        style,
        strong: false,
        colour: muted,
        centred: true,
    };
    let middle = area.y + area.height / 3;
    let top = Rect::new(area.x, middle, area.width, units.px(32));
    line(brush, units, top, quiet(title, TextStyle::Subtitle));
    let under = Rect::new(area.x, middle + units.px(36), area.width, units.px(24));
    paragraph(brush, units, under, said, 20, |text| {
        quiet(text, TextStyle::Caption)
    });
}
