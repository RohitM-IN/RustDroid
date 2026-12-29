//! Where each part of a page goes, and what touching it means. It depends only on the page and
//! the screen, so that drawing and touch cannot disagree.

use crate::Rect;
use crate::design::Measure;
use crate::design::Page;
use crate::design::TextStyle;
use crate::design::Units;
use crate::wrap;

mod dialog;
mod sizes;

pub(super) use dialog::DialogAt;

/// The place of a dialog's input among what can be typed into.
pub const DIALOG: usize = usize::MAX;
/// The place of the page itself, where it takes the keys.
pub(super) const PAGE: usize = usize::MAX - 1;

/// `text` broken into lines of `width` pixels.
fn lines(measure: &dyn Measure, text: &str, style: TextStyle, width: u32) -> Vec<String> {
    wrap(text, width, |line| measure.width(line, style, false))
}

/// What a touch landed on.
#[derive(Debug, Clone, PartialEq)]
pub enum Hit<M> {
    Message(M),
    /// Something to type into, by its place among the blocks.
    Focus(usize),
}

/// A page laid out on a screen, scrolled so far.
pub struct Layout<'a, M> {
    pub(super) page: &'a Page<M>,
    pub(super) units: Units,
    pub(super) back: Option<Rect>,
    pub(super) actions: Vec<Rect>,
    /// The buttons of the bottom bar.
    pub(super) bar: Vec<Rect>,
    pub(super) tabs: Vec<Rect>,
    /// Each block, from the top of what scrolls.
    pub(super) blocks: Vec<Rect>,
    /// The lines of each block that wraps; none for the others.
    pub(super) words: Vec<Vec<String>>,
    /// The part of the screen that scrolls.
    pub(super) view: Rect,
    pub(super) scroll: u32,
    /// How far a spinner has turned.
    pub(super) turn: u32,
    /// How far it can be scrolled.
    most: u32,
    pub(super) dialog: Option<DialogAt>,
}

impl<'a, M: Clone> Layout<'a, M> {
    /// `keyboard` is how much of the bottom the keyboard covers.
    pub fn new(
        page: &'a Page<M>,
        measure: &dyn Measure,
        area: Rect,
        scroll: u32,
        keyboard: u32,
    ) -> Self {
        Self::in_units(page, measure, Units::of(area), scroll, keyboard)
    }

    fn in_units(
        page: &'a Page<M>,
        measure: &dyn Measure,
        units: Units,
        scroll: u32,
        keyboard: u32,
    ) -> Self {
        let area = units.area;
        let px = |u| units.px(u);
        let (left, width) = units.column();
        let top = area.y + px(28);
        let back = page
            .back
            .is_some()
            .then(|| Rect::new(left + px(8), top, px(80), px(40)));
        // Each as wide as its label asks, against the right edge.
        let mut end = (left + width).saturating_sub(px(8));
        let mut actions: Vec<Rect> = page
            .actions
            .iter()
            .rev()
            .map(|action| {
                let label = measure.width(&action.label, TextStyle::Action, true);
                let wide = (label + px(24)).max(px(72));
                end = end.saturating_sub(wide);
                let at = Rect::new(end, top, wide, px(40));
                end = end.saturating_sub(px(4));
                at
            })
            .collect();
        actions.reverse();
        let under = area.y + px(80);
        let tab_width = width.saturating_sub(px(24)) / (page.tabs.len() as u32).max(1);
        let tabs: Vec<Rect> = (0..page.tabs.len() as u32)
            .map(|at| Rect::new(left + px(12) + at * tab_width, under, tab_width, px(40)))
            .collect();
        let under = if tabs.is_empty() {
            under
        } else {
            under + px(48)
        };
        let (x, inner) = (left + px(12), width.saturating_sub(px(24)));
        let mut bottom = (area.y + area.height).saturating_sub(keyboard);
        let above_keys = bottom;
        let count = page.bar.len() as u32;
        let bar: Vec<Rect> = (0..count)
            .map(|at| {
                let wide = inner / count;
                Rect::new(x + at * wide, bottom.saturating_sub(px(60)), wide, px(52))
            })
            .collect();
        if count > 0 {
            bottom = bottom.saturating_sub(px(68));
        }
        let view = Rect::new(area.x, under, area.width, bottom.saturating_sub(under));

        // What fills the page shares what the rest leaves of it.
        let sizes: Vec<_> = page
            .blocks
            .iter()
            .map(|block| sizes::of(block, units, measure, inner))
            .collect();
        let taken: u32 = sizes.iter().map(|s| s.height + s.gap).sum();
        let fills = sizes.iter().filter(|s| s.fills).count() as u32;
        let share = view.height.saturating_sub(taken + px(12)) / fills.max(1);
        let mut y = 0;
        let mut blocks = Vec::with_capacity(sizes.len());
        let mut words = Vec::with_capacity(sizes.len());
        for size in sizes {
            let height = size.height + if size.fills { share } else { 0 };
            blocks.push(Rect::new(x, y, inner, height));
            words.push(size.words);
            y += height + size.gap;
        }
        let most = (y + px(12)).saturating_sub(view.height);

        let dialog = page
            .dialog
            .as_ref()
            .map(|dialog| DialogAt::new(dialog, units, measure, (x, inner), above_keys));

        Self {
            page,
            units,
            back,
            actions,
            bar,
            tabs,
            blocks,
            words,
            view,
            scroll: scroll.min(most),
            turn: 0,
            most,
            dialog,
        }
    }

    /// Draws a spinner as it is after `turn` steps.
    pub(super) fn turned(mut self, turn: u32) -> Self {
        self.turn = turn;
        self
    }

    pub fn most(&self) -> u32 {
        self.most
    }

    /// The height of one of a list's rows, and of the room after it.
    pub(super) fn row_of(&self, detailed: bool) -> (u32, u32) {
        sizes::row(self.units, detailed)
    }

    /// The size of one tile, `columns` across, and the room between them.
    pub(super) fn tile_of(&self, columns: u32, width: u32) -> (u32, u32, u32) {
        sizes::tile(self.units, columns, width)
    }

    /// Where the cell `at` of a grid laid in `area` is.
    pub(super) fn cell_of(&self, area: Rect, columns: u32, count: usize, at: usize) -> Rect {
        let gap = self.units.px(6);
        let rows = (count as u32).div_ceil(columns).max(1);
        let width = area.width.saturating_sub(gap * (columns - 1)) / columns;
        let height = area.height.saturating_sub(gap * (rows - 1)) / rows;
        let (row, column) = (at as u32 / columns, at as u32 % columns);
        Rect::new(
            area.x + column * (width + gap),
            area.y + row * (height + gap),
            width,
            height,
        )
    }
}

#[cfg(test)]
mod tests;
mod touch;
