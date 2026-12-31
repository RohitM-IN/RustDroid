//! What each kind of part looks like. [`block`] sends each to the file of its family.

mod cells;
mod controls;
mod editor;
mod fields;
mod figures;
mod words;

use super::item::item;
use crate::Rect;
use crate::design::Block;
use crate::design::Group;
use crate::design::Units;
use crate::design::edit::Lines;
use rd_ui::skin::Brush;

/// How much of the background is laid over what cannot be used.
pub(super) const FADED: u8 = 150;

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
    /// It is on a card already.
    pub(super) carded: bool,
    /// Where each chip is within the block.
    pub(super) chips: &'a [Rect],
    /// The piece each run of a paragraph of many styles is of.
    pub(super) pieces: &'a [usize],
}

/// Draws one block into `area` of whatever `brush` paints on.
pub(super) fn block<M>(
    brush: &mut Brush,
    units: Units,
    area: Rect,
    part: &Block<M>,
    state: State<'_>,
    cell_of: &dyn Fn(Rect, u32, usize, usize) -> Rect,
) {
    let theme = brush.theme;
    let skin = theme.look.skin();
    match part {
        Block::Group {
            kind: Group::Card, ..
        } => skin.card(brush, area),
        Block::Group { .. } | Block::Gap | Block::Space(_) => {}
        // Drawn where they are, each frame.
        Block::Spinner
        | Block::Drawing(_)
        | Block::Viewer(_)
        | Block::List(_)
        | Block::Tiles(_) => {}

        Block::Label(label) => words::label(brush, units, area, label, state.said),
        Block::Rich(pieces) => words::rich(brush, units, area, pieces, state),
        Block::Empty { title, .. } => words::empty(brush, units, area, title, state.said),

        Block::Button { label, tone, .. } => {
            controls::button(brush, area, label, *tone, state.pressed);
        }
        Block::Icon { icon, .. } => controls::icon(brush, units, area, *icon, state.pressed),
        Block::Chips(chips) => controls::chips(brush, area, chips, state.chips),
        Block::Slider { done, .. } => controls::slider(brush, units, area, *done),
        Block::Progress(done) => skin.bar(brush, area, *done, theme.accent, 0),
        Block::Divider => brush.canvas.round(area, 0.0, theme.muted, 90),

        Block::Input {
            value,
            hint,
            secret,
            ..
        } => fields::input(brush, area, value, hint, *secret, state),
        Block::Editor { value, .. } => editor::editor(brush, units, area, value, state),

        Block::Figures {
            lines, align, card, ..
        } => figures::figures(brush, units, area, lines, *align, *card),
        Block::Grid(grid) => cells::cells(brush, units, area, grid, cell_of),
        Block::Item(row) => {
            let held = (state.pressed, state.carded);
            item(brush, skin, units, area, row, state.said, held);
        }
        Block::Picture { picture, .. } => picture.0.draw(brush.canvas, area),
    }
}
