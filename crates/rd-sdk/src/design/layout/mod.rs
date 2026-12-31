//! Where each part of a page goes, and what touching it means. It depends only on the page and
//! the screen, so that drawing and touch cannot disagree.

use crate::Rect;
use crate::design::Measure;
use crate::design::Node;
use crate::design::Page;
use crate::design::TextStyle;
use crate::design::Units;
use crate::wrap;

mod boxes;
mod caret;
mod chrome;
mod dialog;
mod drag;
mod flex;
mod overlays;
mod rich;
mod sizes;

pub(super) use dialog::DialogAt;

/// How far in from each side a slider's track is, in units, so that its knob is not cut off.
pub(in crate::design) const SLIDER_INSET: u32 = 12;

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
    /// Which blocks are on a card.
    pub(super) carded: Vec<bool>,
    /// The place of the node holding each.
    pub(super) parents: Vec<Option<usize>>,
    /// How far up each is moved by the boxes it is in having been scrolled.
    pub(super) shift: Vec<i32>,
    /// From where to where each can be seen, down what scrolls: the boxes it is in cut it off.
    pub(super) clips: Vec<(i32, i32)>,
    pub(super) units: Units,
    pub(super) back: Option<Rect>,
    pub(super) actions: Vec<Rect>,
    /// The buttons of the bottom bar.
    pub(super) bar: Vec<Rect>,
    /// The round buttons over the bottom.
    pub(super) rounds: Vec<Rect>,
    /// The strip above the bottom bar.
    pub(super) dock: Option<Rect>,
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
    /// Which piece each run of a paragraph of many styles is of; none for the others.
    pub(super) pieces: Vec<Vec<usize>>,
    /// The passing word, and the part of it that does something.
    pub(super) toast: Option<Rect>,
    pub(super) offer: Option<Rect>,
    pub(super) floating: Option<Rect>,
    /// The part of the screen that scrolls.
    pub(super) view: Rect,
    pub(super) scroll: u32,
    /// How far a spinner has turned.
    pub(super) turn: u32,
    /// The symbol button whose name is showing.
    pub(super) tip: Option<usize>,
    /// Where the cursor of what is typed into was put; at the end if not.
    pub(super) caret: Option<usize>,
    /// What is selected of what is typed into.
    pub(super) picked: Option<(usize, usize)>,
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
        let px = |u| units.px(u);
        let (left, width) = units.column();
        let chrome::Chrome {
            back,
            actions,
            tabs,
            menu,
            bar,
            rounds,
            dock,
            view,
            above_keys,
        } = chrome::place(page, measure, units, keyboard);
        // Panes have more of a wide screen than a column does.
        let (left, width) = if page.tree.walk().any(flex::panes) {
            units.panes_column()
        } else {
            (left, width)
        };
        let (x, inner) = (left + px(12), width.saturating_sub(px(24)));

        // What fills the page shares what the rest leaves of it.
        let room = view.height.saturating_sub(px(12));
        let flex::Placed {
            nodes,
            rects: blocks,
            carded,
            parents,
            words,
            chips,
            pieces,
            end: y,
        } = flex::place(page.tree.top(), units, measure, x, inner, room);
        // Room to scroll the last of the page out from under what floats over it.
        let under_button = if page.floating.is_some() { px(72) } else { 0 };
        let most = (y + px(12) + under_button).saturating_sub(view.height);

        let overlays::Overlays {
            toast,
            offer,
            floating,
        } = overlays::place(page, measure, units, view.y + view.height);
        // Nothing floats over a sheet.
        let floating = floating.filter(|_| page.lowered.is_none());

        let dialog = page
            .dialog
            .as_ref()
            .map(|dialog| DialogAt::new(dialog, units, measure, (x, inner), above_keys));

        let count = nodes.len();
        Self {
            page,
            nodes,
            carded,
            parents,
            shift: vec![0; count],
            clips: vec![(i32::MIN, i32::MAX); count],
            units,
            back,
            actions,
            bar,
            rounds,
            dock,
            tabs,
            menu,
            panel: None,
            slid: 1000,
            blocks,
            words,
            chips,
            pieces,
            toast,
            offer,
            floating,
            view,
            scroll: scroll.min(most),
            turn: 0,
            tip: None,
            caret: None,
            picked: None,
            most,
            dialog,
        }
        .scrolled(&[])
        .hung()
    }

    /// How far the side panel can be scrolled, and where its places begin.
    pub(super) fn menu_room(&self) -> (u32, u32) {
        let (area, units) = (self.units.area, self.units);
        let from = units.px(84);
        let tall = self.page.tabs.len() as u32 * units.px(56) + units.px(12);
        let most = tall.saturating_sub(area.height.saturating_sub(from));
        (most, area.y + from)
    }

    /// Brings the side panel out, `slid` out of 1000 of the way; none of it leaves it away.
    pub(super) fn opened(mut self, slid: u32, scrolled: u32) -> Self {
        if !self.page.side || slid == 0 {
            return self;
        }
        let (area, units) = (self.units.area, self.units);
        let wide = units.px(280).min(area.width * 4 / 5);
        self.slid = slid.min(1000);
        let (most, from) = self.menu_room();
        let scrolled = scrolled.min(most);
        self.panel = Some(Rect::new(area.x, area.y, wide, area.height));
        // A row gone above where they begin is not there to be seen or touched.
        self.tabs = (0..self.page.tabs.len() as u32)
            .map(|at| {
                let y = i64::from(from + at * units.px(56)) - i64::from(scrolled);
                let gone = y < i64::from(from);
                let height = if gone { 0 } else { units.px(52) };
                Rect::new(
                    area.x + units.px(12),
                    y.max(i64::from(from)) as u32,
                    wide.saturating_sub(units.px(24)),
                    height,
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

    /// Puts the cursor of what is typed into.
    pub fn cursor(mut self, caret: Option<usize>) -> Self {
        self.caret = caret;
        self
    }

    /// Shows the name of a symbol button.
    pub(super) fn tipped(mut self, at: Option<usize>) -> Self {
        self.tip = at;
        self
    }

    /// The sheet over the page, if one is up, and where on the screen it is.
    pub(super) fn sheet(&self) -> Option<(usize, Rect)> {
        let at = self.nodes.iter().position(|node| flex::sheet(node))?;
        let area = self.blocks[at];
        let y = self.view.y + area.y;
        Some((at, Rect::new(area.x, y, area.width, area.height)))
    }

    pub(super) fn picking(mut self, picked: Option<(usize, usize)>) -> Self {
        self.picked = picked;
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
