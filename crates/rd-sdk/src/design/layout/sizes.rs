//! How tall each part is, and the parts within the larger ones.

use super::lines;
use crate::Rect;
use crate::design::{Block, Chip, Height, Measure, Node, TextStyle, Units};

/// The most lines a row's detail takes.
const DETAIL_LINES: usize = 3;

pub(super) struct Size {
    pub(super) height: u32,
    /// The lines of what wraps.
    pub(super) words: Vec<String>,
    /// Where each chip is, from the block's top left corner.
    pub(super) chips: Vec<Rect>,
    /// The piece each run of a paragraph of many styles is of.
    pub(super) pieces: Vec<usize>,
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

/// How wide what is in it is, on one line. `None` for what is as wide as it is let be.
pub(super) fn natural<M>(block: &Block<M>, units: Units, measure: &dyn Measure) -> Option<u32> {
    let px = |u| units.px(u);
    let wide = |text: &str, style, strong| measure.width(text, style, strong);
    let longest = |text: &str, style| text.lines().map(|line| wide(line, style, false)).max();
    let each = |labels: &mut dyn Iterator<Item = &str>, around: u32| {
        labels
            .map(|label| wide(label, TextStyle::Action, true) + around)
            .sum::<u32>()
    };
    Some(match block {
        Block::Label(label) => longest(&label.text, label.style)? + px(label.inset * 2),
        Block::Button { label, .. } => (wide(label, TextStyle::Action, true) + px(32)).max(px(72)),
        Block::Item(item) => {
            let title = wide(&item.title, TextStyle::Body, false);
            title.max(wide(&item.detail, TextStyle::Caption, false)) + px(112)
        }
        Block::Chips(chips) => {
            let labels = &mut chips.iter().map(|chip| chip.label.as_str());
            each(labels, px(28)) + px(8) * (chips.len() as u32).saturating_sub(1)
        }
        Block::Segmented { options, .. } => {
            each(&mut options.iter().map(|(label, _)| label.as_str()), px(24))
        }
        Block::Crumbs(parts) => each(&mut parts.iter().map(|(label, _)| label.as_str()), px(24)),
        Block::Icon { .. } => px(48),
        _ => return None,
    })
}

/// Whether it takes a share of the room left on the page.
pub(super) fn fills<M>(block: &Block<M>) -> bool {
    let height = match block {
        Block::Space(height) | Block::Figures { height, .. } => *height,
        Block::Grid(grid) => grid.height,
        Block::Drawing(drawing) => drawing.height,
        Block::Editor { .. } | Block::Empty { .. } | Block::Viewer(_) => Height::Fill,
        _ => return false,
    };
    height == Height::Fill
}

pub(super) fn of<M>(node: &Node<M>, units: Units, measure: &dyn Measure, inner: u32) -> Size {
    let px = |u| units.px(u);
    let mut words = Vec::new();
    let mut places = Vec::new();
    let mut pieces = Vec::new();
    let tall = |height: Height, least: u32| match height {
        Height::Units(units) => px(units),
        Height::Fill => px(least),
    };
    let height = match &node.block {
        // As tall as what it holds, which the layout sees to.
        Block::Group { .. } => 0,
        Block::Label(label) => match label.step {
            None => px(28),
            Some(step) => {
                let room = inner.saturating_sub(px(label.inset * 2));
                words = lines(measure, &label.text, label.style, room);
                words.len() as u32 * px(step) + px(8)
            }
        },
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
            px(56) + more + bar
        }
        Block::Gap => px(10),
        Block::Space(height) => tall(*height, 0),
        Block::Button { .. } => px(48),
        Block::Input { .. } => px(56),
        Block::Chips(all) => {
            let (at, height) = chips(all, units, measure, inner);
            places = at;
            height
        }
        Block::Icon { .. } => px(48),
        Block::Rich(all) => {
            let (runs, height) = super::rich::set(all, units, measure, inner);
            for run in runs {
                words.push(run.text);
                places.push(run.at);
                pieces.push(run.piece);
            }
            height + px(8)
        }
        Block::Divider => px(1).max(1),
        Block::Editor { .. } => tall(Height::Fill, 120),
        Block::Progress(_) => px(8),
        Block::Spinner => px(48),
        Block::Empty { hint, .. } => {
            words = lines(measure, hint, TextStyle::Caption, inner);
            tall(Height::Fill, 120)
        }
        Block::Figures { height, .. } => tall(*height, 48),
        Block::Grid(grid) => tall(grid.height, 48),
        Block::Drawing(drawing) => tall(drawing.height, 48),
        Block::Slider { .. } => px(40),
        Block::Segmented { .. } => px(44),
        Block::Stepper { .. } => px(56),
        Block::Picture { height, .. } => px(*height),
        Block::Viewer(_) => tall(Height::Fill, 160),
        Block::List(rows) => {
            let (height, gap) = row(units, rows.detailed);
            rows.count as u32 * (height + gap)
        }
        Block::Tiles(tiles) => {
            let (_, height, gap) = tile(units, tiles.columns, inner);
            let rows = (tiles.count as u32).div_ceil(tiles.columns);
            rows * (height + gap)
        }
        Block::Crumbs(_) => px(32),
    };
    Size {
        height,
        words,
        chips: places,
        pieces,
    }
}
