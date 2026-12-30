//! Where each part of a page goes, and what touching it means. It depends only on the page and
//! the screen, so that drawing and touch cannot disagree.

use crate::Rect;
use crate::design::Measure;
use crate::design::Node;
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
    /// The button of the side panel, or outside the panel while it is out.
    Menu,
}

/// A page laid out on a screen, scrolled so far.
pub struct Layout<'a, M> {
    pub(super) page: &'a Page<M>,
    /// The nodes of the page's tree, from the top down. A block's place is its place here.
    pub(super) nodes: Vec<&'a Node<M>>,
    pub(super) units: Units,
    pub(super) back: Option<Rect>,
    pub(super) actions: Vec<Rect>,
    /// The buttons of the bottom bar.
    pub(super) bar: Vec<Rect>,
    /// The places: a row under the title, or the rows of the side panel while it is out.
    pub(super) tabs: Vec<Rect>,
    /// The button that brings the side panel out.
    pub(super) menu: Option<Rect>,
    /// The side panel, while it is out.
    pub(super) panel: Option<Rect>,
    /// How much of it has come in, out of 1000.
    pub(super) slid: u32,
    /// Each block, from the top of what scrolls.
    pub(super) blocks: Vec<Rect>,
    /// The lines of each block that wraps; none for the others.
    pub(super) words: Vec<Vec<String>>,
    /// Where the chips of each block are within it; none for the others.
    pub(super) chips: Vec<Vec<Rect>>,
    /// The passing word, and the part of it that does something.
    pub(super) toast: Option<Rect>,
    pub(super) offer: Option<Rect>,
    pub(super) floating: Option<Rect>,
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
        // As wide as their words, sharing what is over, so that none is cut short while all
        // of them fit.
        let room = width.saturating_sub(px(32));
        let labels: Vec<u32> = page
            .tabs
            .iter()
            .map(|(label, _)| measure.width(label, TextStyle::Action, true))
            .collect();
        let count = (labels.len() as u32).max(1);
        let words: u32 = labels.iter().sum();
        let spare = room.saturating_sub(words) / count;
        let mut from = left + px(16);
        let tabs: Vec<Rect> = labels
            .iter()
            .map(|&label| {
                let wide = if words > room {
                    room / count
                } else {
                    label + spare
                };
                let at = Rect::new(from, under, wide, px(40));
                from += wide;
                at
            })
            .collect();
        // In a side panel they take no room on the page.
        let tabs = if page.side { Vec::new() } else { tabs };
        let menu = (page.side && page.back.is_none())
            .then(|| Rect::new(left + px(8), top, px(40), px(40)));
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
        let nodes: Vec<_> = page.tree.walk().collect();
        let sizes: Vec<_> = nodes
            .iter()
            .map(|node| sizes::of(node, units, measure, inner))
            .collect();
        let taken: u32 = sizes.iter().map(|s| s.height + s.gap).sum();
        let fills = sizes.iter().filter(|s| s.fills).count() as u32;
        let share = view.height.saturating_sub(taken + px(12)) / fills.max(1);
        let mut y = 0;
        let mut blocks = Vec::with_capacity(sizes.len());
        let mut words = Vec::with_capacity(sizes.len());
        let mut chips = Vec::with_capacity(sizes.len());
        for size in sizes {
            let height = size.height + if size.fills { share } else { 0 };
            blocks.push(Rect::new(x, y, inner, height));
            words.push(size.words);
            chips.push(size.chips);
            y += height + size.gap;
        }
        // Room to scroll the last of the page out from under what floats over it.
        let under_button = if page.floating.is_some() { px(72) } else { 0 };
        let most = (y + px(12) + under_button).saturating_sub(view.height);

        let under = view.y + view.height;
        let toast = (!page.toast.is_empty()).then(|| {
            let label = page.offer.as_ref().map_or(0, |(label, _)| {
                measure.width(label, TextStyle::Action, true) + px(24)
            });
            let text = measure.width(&page.toast, TextStyle::Caption, false);
            let wide = (text + label + px(32)).min(width);
            let high = px(if label > 0 { 48 } else { 36 });
            let at = Rect::new(
                left + (width - wide) / 2,
                under.saturating_sub(high + px(8)),
                wide,
                high,
            );
            let offer = (label > 0).then(|| {
                let from = (at.x + at.width).saturating_sub(label + px(8));
                Rect::new(from, at.y, label, high)
            });
            (at, offer)
        });
        let (toast, offer) = toast.map_or((None, None), |(at, offer)| (Some(at), offer));
        let floating = page.floating.as_ref().map(|(label, _)| {
            let wide = measure.width(label, TextStyle::Action, true) + px(40);
            let wide = wide.max(px(56)).min(inner);
            // Above the passing word, where there is one.
            let bottom = toast.map_or(under, |at| at.y);
            Rect::new(
                (x + inner).saturating_sub(wide + px(4)),
                bottom.saturating_sub(px(64)),
                wide,
                px(56),
            )
        });

        let dialog = page
            .dialog
            .as_ref()
            .map(|dialog| DialogAt::new(dialog, units, measure, (x, inner), above_keys));

        Self {
            page,
            nodes,
            units,
            back,
            actions,
            bar,
            tabs,
            menu,
            panel: None,
            slid: 1000,
            blocks,
            words,
            chips,
            toast,
            offer,
            floating,
            view,
            scroll: scroll.min(most),
            turn: 0,
            most,
            dialog,
        }
    }

    /// Brings the side panel out, `slid` out of 1000 of the way; none of it leaves it away.
    pub(super) fn opened(mut self, slid: u32) -> Self {
        if !self.page.side || slid == 0 {
            return self;
        }
        let (area, units) = (self.units.area, self.units);
        let wide = units.px(280).min(area.width * 4 / 5);
        self.slid = slid.min(1000);
        self.panel = Some(Rect::new(area.x, area.y, wide, area.height));
        self.tabs = (0..self.page.tabs.len() as u32)
            .map(|at| {
                Rect::new(
                    area.x + units.px(12),
                    area.y + units.px(84) + at * units.px(56),
                    wide.saturating_sub(units.px(24)),
                    units.px(52),
                )
            })
            .collect();
        self
    }

    /// A question or the side panel is over the page, which then answers nothing.
    pub(super) fn covered(&self) -> bool {
        self.dialog.is_some() || self.panel.is_some()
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
