//! Rows dragged into order, and the row a finger swipes.

use super::Layout;
use crate::Rect;
use crate::design::item::Movable;
use crate::design::{Block, Item};

impl<M: Clone> Layout<'_, M> {
    /// Where on the screen a block is.
    fn on_screen(&self, at: usize) -> Rect {
        let area = self.blocks[at];
        let y = self.view.y as i32 + area.y as i32 - self.shift[at] - self.scroll as i32;
        let (top, below) = self.seen_between(at);
        let from = y.max(top as i32);
        let to = (y + area.height as i32).min(below as i32).max(from);
        Rect::new(area.x, from as u32, area.width, (to - from) as u32)
    }

    fn movable(&self, at: usize) -> Option<Movable<M>> {
        match &self.nodes.get(at)?.block {
            Block::Item(Item {
                movable,
                enabled: true,
                ..
            }) => *movable,
            _ => None,
        }
    }

    /// The row whose handle is under a point.
    pub(crate) fn handle_at(&self, x: i32, y: i32) -> Option<usize> {
        if self.covered() {
            return None;
        }
        // Only what a touch reaches: not what is under a sheet, or cannot be used.
        let (at, x, _) = self.block_at(x, y)?;
        let from = self.blocks[at].width.saturating_sub(self.units.px(64));
        (self.movable(at).is_some() && x >= from as i32).then_some(at)
    }

    /// The row that the one at `at` would change places with, were it let go at `y`.
    fn target(&self, at: usize, y: i32) -> usize {
        (0..self.nodes.len())
            .filter(|&other| self.parents[other] == self.parents[at])
            .filter(|&other| self.movable(other).is_some())
            .min_by_key(|&other| {
                let row = self.on_screen(other);
                (y - (row.y + row.height / 2) as i32).abs()
            })
            .unwrap_or(at)
    }

    /// The message of letting the row at `at` go at `y`, if that moves it.
    pub(crate) fn dropped(&self, at: usize, y: i32) -> Option<M> {
        let (from, moved) = self.movable(at)?;
        let (to, _) = self.movable(self.target(at, y))?;
        (from != to).then(|| moved(from, to))
    }

    /// The row being dragged, and the line where it would go, were it let go at `y`.
    pub(crate) fn dragging(&self, at: usize, y: i32) -> (Rect, Option<Rect>) {
        let to = self.target(at, y);
        let row = self.on_screen(to);
        let under = if to > at { row.y + row.height } else { row.y };
        let line = Rect::new(
            row.x,
            under.saturating_sub(self.units.px(2)),
            row.width,
            self.units.px(4),
        );
        (self.on_screen(at), (to != at).then_some(line))
    }

    /// The part of the screen that scrolls.
    pub(crate) fn view(&self) -> Rect {
        self.view
    }

    /// Where on the screen a block is, or of a long list only its `row`.
    pub(crate) fn pressed(&self, at: usize, row: usize) -> Rect {
        let shown = self.on_screen(at);
        let Block::List(rows) = &self.nodes[at].block else {
            return shown;
        };
        let (height, gap) = self.row_of(rows.detailed);
        let area = self.blocks[at];
        let top = self.view.y as i32 + area.y as i32 - self.shift[at] - self.scroll as i32
            + (row as u32 * (height + gap)) as i32;
        let (from, below) = self.seen_between(at);
        let start = top.max(from as i32);
        let end = (top + height as i32).min(below as i32).max(start);
        Rect::new(shown.x, start as u32, shown.width, (end - start) as u32)
    }

    /// The part of the screen that a sideways drag from a point moves: a row that is swiped
    /// away, or else what scrolls, where there is a tab to go to by it.
    pub(crate) fn swipes(&self, x: i32, y: i32, dx: i32) -> Option<Rect> {
        if self.dismissed(x, y).is_some() {
            let (at, _, within) = self.block_at(x, y)?;
            let block = &self.nodes[at].block;
            let row = match block {
                Block::List(_) => self.entry(block, self.blocks[at].width, 0, within)?,
                _ => 0,
            };
            return Some(self.pressed(at, row));
        }
        let by = if dx < 0 { 1 } else { -1 };
        self.beside(by).map(|_| self.view)
    }
}
