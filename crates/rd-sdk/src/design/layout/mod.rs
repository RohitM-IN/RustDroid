//! Where each part of a page goes, and what touching it means. It depends only on the page and
//! the screen, so that drawing and touch cannot disagree.

use crate::Rect;
use crate::design::Block;
use crate::design::Page;
use crate::design::Units;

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
    pub(super) tabs: Vec<Rect>,
    /// Each block, from the top of what scrolls.
    pub(super) blocks: Vec<Rect>,
    /// The part of the screen that scrolls.
    pub(super) view: Rect,
    pub(super) scroll: u32,
    /// How far it can be scrolled.
    most: u32,
    /// The question's panel, its cancel and its confirm.
    pub(super) dialog: Option<[Rect; 3]>,
}

impl<'a, M: Clone> Layout<'a, M> {
    /// `keyboard` is how much of the bottom the keyboard covers.
    pub fn new(page: &'a Page<M>, area: Rect, scroll: u32, keyboard: u32) -> Self {
        Self::in_units(page, Units::of(area), scroll, keyboard)
    }

    fn in_units(page: &'a Page<M>, units: Units, scroll: u32, keyboard: u32) -> Self {
        let area = units.area;
        let px = |u| units.px(u);
        let (left, width) = units.column();
        let top = area.y + px(28);
        let back = page
            .back
            .is_some()
            .then(|| Rect::new(left + px(8), top, px(80), px(40)));
        let count = page.actions.len() as u32;
        let end = (left + width).saturating_sub(px(8));
        let actions = (0..count)
            .map(|at| {
                let x = end.saturating_sub((count - at) * px(76) - px(4));
                Rect::new(x, top, px(72), px(40))
            })
            .collect();
        let bar = area.y + px(80);
        let tab_width = width.saturating_sub(px(24)) / (page.tabs.len() as u32).max(1);
        let tabs: Vec<Rect> = (0..page.tabs.len() as u32)
            .map(|at| Rect::new(left + px(12) + at * tab_width, bar, tab_width, px(40)))
            .collect();
        let under = if tabs.is_empty() { bar } else { bar + px(48) };
        let bottom = (area.y + area.height).saturating_sub(keyboard);
        let view = Rect::new(area.x, under, area.width, bottom.saturating_sub(under));

        let (x, inner) = (left + px(12), width.saturating_sub(px(24)));
        let mut y = 0;
        let blocks: Vec<Rect> = page
            .blocks
            .iter()
            .map(|block| {
                let rest = view.height.saturating_sub(y + px(12));
                let (height, gap) = match block {
                    Block::Header(_) | Block::Note(_) => (px(28), px(4)),
                    Block::Item(item) if item.progress.is_some() => (px(72), px(2)),
                    Block::Item(_) => (px(56), px(2)),
                    Block::Gap => (px(10), 0),
                    Block::Button { .. } => (px(48), px(8)),
                    Block::Input { .. } => (px(56), px(8)),
                    Block::Editor { .. } => (rest.max(px(120)), 0),
                    Block::Progress(_) => (px(8), px(16)),
                    Block::Empty { .. } => (rest.max(px(120)), 0),
                };
                let area = Rect::new(x, y, inner, height);
                y += height + gap;
                area
            })
            .collect();
        let most = (y + px(12)).saturating_sub(view.height);

        let dialog = page.dialog.as_ref().map(|_| {
            let height = px(180);
            let panel = Rect::new(x, bottom.saturating_sub(height + px(12)), inner, height);
            let button = inner.saturating_sub(px(44)) / 2;
            let row = panel.y + height - px(64);
            [
                panel,
                Rect::new(panel.x + px(16), row, button, px(48)),
                Rect::new(panel.x + px(28) + button, row, button, px(48)),
            ]
        });

        Self {
            page,
            units,
            back,
            actions,
            tabs,
            blocks,
            view,
            scroll: scroll.min(most),
            most,
            dialog,
        }
    }

    pub fn most(&self) -> u32 {
        self.most
    }
}

#[cfg(test)]
mod tests;
mod touch;
