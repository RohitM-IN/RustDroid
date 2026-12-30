//! How tall each part is, and the parts within the larger ones.

use super::lines;
use crate::Rect;
use crate::design::{Block, Chip, Height, Measure, TextStyle, Units};

/// The most lines a row's detail takes.
const DETAIL_LINES: usize = 3;

pub(super) struct Size {
    pub(super) height: u32,
    /// Room after it.
    pub(super) gap: u32,
    /// Takes a share of what is left, on top of `height`.
    pub(super) fills: bool,
    /// The lines of what wraps.
    pub(super) words: Vec<String>,
    /// Where each chip is, from the block's top left corner.
    pub(super) chips: Vec<Rect>,
}

/// Chips side by side, going on to another line when one is full. Gives their height too.
fn chips<M>(
    chips: &[Chip<M>],
    units: Units,
    measure: &dyn Measure,
    inner: u32,
) -> (Vec<Rect>, u32) {
    let (high, gap) = (units.px(36), units.px(8));
    let (mut x, mut y) = (0, 0);
    let places = chips
        .iter()
        .map(|chip| {
            let label = measure.width(&chip.label, TextStyle::Action, true);
            let wide = (label + units.px(28)).min(inner);
            if x > 0 && x + wide > inner {
                (x, y) = (0, y + high + gap);
            }
            let at = Rect::new(x, y, wide, high);
            x += wide + gap;
            at
        })
        .collect();
    (places, if chips.is_empty() { 0 } else { y + high })
}

/// A list's row: its height and the room after it.
pub(super) fn row(units: Units, detailed: bool) -> (u32, u32) {
    (units.px(if detailed { 60 } else { 56 }), units.px(2))
}

/// A tile: its width and height, and the room between tiles.
pub(super) fn tile(units: Units, columns: u32, width: u32) -> (u32, u32, u32) {
    let gap = units.px(8);
    let wide = width.saturating_sub(gap * (columns - 1)) / columns;
    (wide, units.px(160), gap)
}

pub(super) fn of<M>(block: &Block<M>, units: Units, measure: &dyn Measure, inner: u32) -> Size {
    let px = |u| units.px(u);
    let mut words = Vec::new();
    let mut fills = false;
    let mut places = Vec::new();
    let mut tall = |height: Height, least: u32| match height {
        Height::Units(units) => px(units),
        Height::Fill => {
            fills = true;
            px(least)
        }
    };
    let (height, gap) = match block {
        Block::Header(_) => (px(28), px(4)),
        Block::Note(text) => {
            words = lines(measure, text, TextStyle::Caption, inner);
            (words.len() as u32 * px(20) + px(8), px(4))
        }
        Block::Text(text) => {
            let room = inner.saturating_sub(px(8));
            words = lines(measure, text, TextStyle::Body, room);
            (words.len() as u32 * px(24) + px(8), px(4))
        }
        Block::Item(item) => {
            if !item.detail.is_empty() {
                let room = item.words_width(units, inner);
                words = lines(measure, &item.detail, TextStyle::Caption, room);
                if words.len() > DETAIL_LINES {
                    words.truncate(DETAIL_LINES);
                    words[DETAIL_LINES - 1].push('…');
                }
            }
            let more = words.len().saturating_sub(1) as u32 * px(20);
            let bar = if item.progress.is_some() { px(16) } else { 0 };
            (px(56) + more + bar, px(2))
        }
        Block::Gap => (px(10), 0),
        Block::Space(height) => (tall(*height, 0), 0),
        Block::Button { .. } => (px(48), px(8)),
        Block::Input { .. } => (px(56), px(8)),
        Block::Chips(all) => {
            let (at, height) = chips(all, units, measure, inner);
            places = at;
            (height, px(8))
        }
        Block::Divider => (px(1).max(1), px(12)),
        Block::Editor { .. } => (tall(Height::Fill, 120), 0),
        Block::Progress(_) => (px(8), px(16)),
        Block::Spinner => (px(48), px(8)),
        Block::Empty { hint, .. } => {
            words = lines(measure, hint, TextStyle::Caption, inner);
            (tall(Height::Fill, 120), 0)
        }
        Block::Figures { height, .. } => (tall(*height, 48), px(8)),
        Block::Grid(grid) => (tall(grid.height, 48), px(8)),
        Block::Drawing(drawing) => (tall(drawing.height, 48), px(8)),
        Block::Slider { .. } => (px(40), px(8)),
        Block::Segmented { .. } => (px(44), px(8)),
        Block::Stepper { .. } => (px(56), px(2)),
        Block::Picture { height, .. } => (px(*height), px(8)),
        Block::Viewer(_) => (tall(Height::Fill, 160), 0),
        Block::List(rows) => {
            let (height, gap) = row(units, rows.detailed);
            (rows.count as u32 * (height + gap), 0)
        }
        Block::Tiles(tiles) => {
            let (_, height, gap) = tile(units, tiles.columns, inner);
            let rows = (tiles.count as u32).div_ceil(tiles.columns);
            (rows * (height + gap), 0)
        }
        Block::Crumbs(_) => (px(32), px(8)),
    };
    Size {
        height,
        gap,
        fills,
        words,
        chips: places,
    }
}
