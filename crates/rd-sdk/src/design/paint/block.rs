//! What each part of a page looks like.

use super::item::{art, item};
use super::text::Line;
use super::text::line;
use super::text::paragraph;
use crate::Rect;
use crate::design::Align;
use crate::design::Block;
use crate::design::Group;
use crate::design::TextStyle;
use crate::design::Tone;
use crate::design::Units;
use crate::design::block::Figure;
use crate::design::edit::{self, Lines};
use crate::design::icon;
use crate::design::parts::{Face, Grid};
use rd_ui::skin::Brush;

/// How much of the background is laid over what cannot be used.
pub(super) const FADED: u8 = 150;

/// Draws one block into `area` of whatever `brush` paints on.
/// How a block is at the moment.
#[derive(Clone, Copy)]
pub(super) struct State<'a> {
    /// The lines of what wraps.
    pub(super) said: &'a [String],
    pub(super) focused: bool,
    /// Where the cursor of the block typed into was put.
    pub(super) caret: Option<usize>,
    /// What is selected of it.
    pub(super) picked: Option<(usize, usize)>,
    /// The lines of an editor.
    pub(super) lines: Option<&'a Lines>,
    pub(super) pressed: bool,
    /// Where each chip is within the block.
    pub(super) chips: &'a [Rect],
    /// The piece each run of a paragraph of many styles is of.
    pub(super) pieces: &'a [usize],
}

pub(super) fn block<M>(
    brush: &mut Brush,
    units: Units,
    area: Rect,
    part: &Block<M>,
    state: State<'_>,
    cell_of: &dyn Fn(Rect, u32, usize, usize) -> Rect,
) {
    let State {
        said,
        focused,
        caret,
        picked,
        lines,
        pressed,
        chips,
        pieces,
    } = state;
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
        Block::Group {
            kind: Group::Card, ..
        } => skin.card(brush, area),
        Block::Group { .. } => {}
        Block::Label(label) => {
            let of = |text| Line {
                text,
                style: label.style,
                strong: false,
                colour: if label.muted { theme.muted } else { theme.text },
                centred: false,
            };
            let inside = Rect::new(
                area.x + px(label.inset),
                area.y,
                area.width.saturating_sub(px(label.inset * 2)),
                area.height,
            );
            match label.step {
                Some(step) => paragraph(brush, units, inside, said, step, of),
                None => line(brush, units, inside, of(&label.text)),
            }
        }
        Block::Item(row) => item(brush, skin, units, area, row, said, pressed),
        Block::Gap | Block::Space(_) => {}
        Block::Figures {
            lines, align, card, ..
        } => figures(brush, units, area, lines, *align, *card),
        Block::Grid(grid) => cells(brush, units, area, grid, cell_of),
        Block::Slider { done, .. } => {
            let track = Rect::new(area.x, area.y + px(17), area.width, px(6));
            skin.bar(brush, track, *done, theme.accent, px(12));
        }
        Block::Segmented { chosen, options } => {
            skin.card(brush, area);
            let wide = area.width / (options.len() as u32).max(1);
            for (at, (label, _)) in (0u32..).zip(options) {
                let part = Rect::new(area.x + at * wide, area.y, wide, area.height);
                if at as usize == *chosen {
                    skin.button(brush, part, label, Tone::Usual);
                } else {
                    line(brush, units, part, quiet(label, TextStyle::Action, true));
                }
            }
        }
        Block::Stepper { title, value, .. } => {
            skin.card(brush, area);
            let end = area.x + area.width;
            let button = |x| Rect::new(x, area.y + px(8), px(48), px(40));
            let name = Rect::new(area.x + px(16), area.y, area.width / 2, area.height);
            line(brush, units, name, plain(title, theme.text));
            skin.button(brush, button(end - px(56)), "+", Tone::Quiet);
            skin.button(brush, button(end - px(160)), "−", Tone::Quiet);
            let between = Rect::new(end - px(108), area.y, px(48), area.height);
            let mut words = plain(value, theme.text);
            words.centred = true;
            line(brush, units, between, words);
        }
        Block::Crumbs(parts) => {
            let wide = area.width / (parts.len() as u32).max(1);
            for (at, (name, _)) in (0u32..).zip(parts) {
                let width = wide.saturating_sub(px(4));
                let part = Rect::new(area.x + at * wide, area.y, width, px(32));
                let here = at as usize + 1 == parts.len();
                let tone = if here { Tone::Usual } else { Tone::Quiet };
                skin.button(brush, part, name, tone);
            }
        }
        Block::Picture { picture, .. } => picture.0.draw(brush.canvas, area),
        // Drawn where they are, each frame.
        Block::Spinner
        | Block::Drawing(_)
        | Block::Viewer(_)
        | Block::List(_)
        | Block::Tiles(_) => {}
        Block::Button { label, tone, .. } => {
            skin.button(brush, area, label, *tone);
            if pressed {
                skin.pressed(brush, area);
            }
        }
        Block::Input {
            value,
            hint,
            secret,
            ..
        } => {
            let caret = caret.map_or(value.len(), |c| edit::boundary(value, c));
            let dots;
            let mut at = caret;
            let shown = if *secret {
                at = value[..caret].chars().count() * '•'.len_utf8();
                dots = "•".repeat(value.chars().count());
                &dots
            } else {
                value
            };
            // The same places, in what is shown.
            let place = |at: usize| {
                let at = edit::boundary(value, at);
                if *secret {
                    value[..at].chars().count() * '•'.len_utf8()
                } else {
                    at
                }
            };
            let picked = picked.map_or(0..0, |(from, to)| place(from)..place(to));
            skin.field_at(brush, area, shown, hint, focused.then_some(at), picked);
        }
        Block::Chips(all) => {
            for (chip, at) in all.iter().zip(chips) {
                let part = Rect::new(area.x + at.x, area.y + at.y, at.width, at.height);
                let tone = if chip.on { Tone::Usual } else { Tone::Quiet };
                skin.button(brush, part, &chip.label, tone);
            }
        }
        Block::Icon { icon, .. } => {
            if pressed {
                let round = area.height as f32 / 2.0;
                brush.canvas.round(area, round, theme.text, 28);
            }
            icon::draw(brush.canvas, area, px(24), *icon, theme.text);
        }
        Block::Rich(all) => {
            for ((run, text), &piece) in chips.iter().zip(said).zip(pieces) {
                let part = &all[piece];
                let colour = if part.tap.is_some() {
                    theme.accent
                } else if part.muted {
                    theme.muted
                } else {
                    theme.text
                };
                let at = Rect::new(area.x + run.x, area.y + run.y, run.width, run.height);
                if let Some(picture) = &part.picture {
                    picture.0.draw(brush.canvas, at);
                    continue;
                }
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
        Block::Divider => {
            brush.canvas.round(area, 0.0, theme.muted, 90);
        }
        Block::Editor { value, .. } => {
            skin.card(brush, area);
            let Some(lines) = lines else {
                return;
            };
            let font = &brush.fonts.regular;
            let size = units.text(skin.design().body);
            let step = px(24);
            let room = (area.height.saturating_sub(px(24)) / step).max(1) as usize;
            let (x, top) = (area.x + px(16), area.y + px(12));
            let shown = lines.all.iter().skip(lines.first).take(room);
            for (y, range) in (top..).step_by(step as usize).zip(shown) {
                if let Some(picked @ (from, to)) = picked {
                    let from = edit::boundary(value, from.clamp(range.start, range.end));
                    let to = edit::boundary(value, to.clamp(range.start, range.end));
                    if to > from {
                        let left = x + font.width(&value[range.start..from], size);
                        let wide = font.width(&value[from..to], size);
                        let mark = Rect::new(left, y, wide, step);
                        brush.canvas.round(mark, 0.0, theme.accent, 90);
                        for (end, x) in [(picked.0, left), (picked.1, left + wide)] {
                            if (range.start..=range.end).contains(&end) {
                                brush.canvas.circle(x, y + step, px(4), theme.accent);
                            }
                        }
                    }
                }
                let text = &value[range.clone()];
                brush.canvas.text(font, text, x, y, size, theme.text);
            }
            if focused {
                let caret = caret.map_or(value.len(), |c| edit::boundary(value, c));
                let start = lines.all[lines.at].start;
                let y = top + (lines.at - lines.first) as u32 * step;
                let after = x + font.width(&value[start..caret], size) + 2;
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

fn plain(text: &str, colour: u32) -> Line<'_> {
    Line {
        text,
        style: TextStyle::Body,
        strong: false,
        colour,
        centred: false,
    }
}

/// Lines one below another, halfway down, each made smaller if it is too wide.
fn figures(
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

fn cells<M>(
    brush: &mut Brush,
    units: Units,
    area: Rect,
    grid: &Grid<M>,
    cell_of: &dyn Fn(Rect, u32, usize, usize) -> Rect,
) {
    let theme = brush.theme;
    let skin = theme.look.skin();
    for (at, cell) in grid.cells.iter().enumerate() {
        let part = cell_of(area, grid.columns, grid.cells.len(), at);
        match &cell.face {
            Face::Blank => {}
            Face::Word => {
                let words = Line {
                    text: &cell.label,
                    style: TextStyle::Caption,
                    strong: true,
                    colour: theme.muted,
                    centred: true,
                };
                line(brush, units, part, words);
            }
            Face::Button(tone) => skin.button(brush, part, &cell.label, *tone),
            Face::Key(accent) => skin.key(brush, part, &cell.label, *accent),
            Face::Chip(picture) => {
                skin.card(brush, part);
                let middle = (part.x + part.width / 2, part.y + part.height * 2 / 5);
                art(brush, units, middle, picture, &cell.label);
                let top = part.y + part.height.saturating_sub(units.px(28));
                let under = Rect::new(part.x, top, part.width, units.px(24));
                let words = Line {
                    text: &cell.label,
                    style: TextStyle::Caption,
                    strong: true,
                    colour: theme.text,
                    centred: true,
                };
                line(brush, units, under, words);
            }
        }
    }
}
