//! The boxes within a page that scroll by themselves.

use super::{Layout, flex};
use crate::design::Id;

/// How far the content of the box at `at` can be scrolled.
fn most<M>(layout: &Layout<'_, M>, at: usize) -> u32 {
    let end = (0..layout.nodes.len())
        .filter(|&i| layout.parents[i] == Some(at))
        .map(|i| {
            layout.blocks[i].y
                + layout.blocks[i].height
                + layout.units.px(layout.nodes[i].style.below)
        })
        .max()
        .unwrap_or(0);
    let area = layout.blocks[at];
    end.saturating_sub(area.y + area.height)
}

impl<M: Clone> Layout<'_, M> {
    /// Scrolls the boxes as far as `to` says, by the node of each.
    pub(crate) fn scrolled(mut self, to: &[(Id, u32)]) -> Self {
        for at in 0..self.nodes.len() {
            // What holds a node comes before it, and so has been seen to.
            let Some(above) = self.parents[at] else {
                continue;
            };
            let (mut shift, mut clip) = (self.shift[above], self.clips[above]);
            if flex::scrolls(self.nodes[above]) {
                let area = self.blocks[above];
                let top = area.y as i32 - shift;
                clip = (clip.0.max(top), clip.1.min(top + area.height as i32));
                shift += self.offset(above, to) as i32;
            }
            (self.shift[at], self.clips[at]) = (shift, clip);
        }
        self
    }

    fn offset(&self, at: usize, to: &[(Id, u32)]) -> u32 {
        let id = self.nodes[at].id;
        let asked = to.iter().find(|(of, _)| *of == id).map_or(0, |&(_, to)| to);
        asked.min(most(self, at))
    }

    /// The rows of the screen between which the node at `at` can be seen.
    pub(crate) fn seen_between(&self, at: usize) -> (u32, u32) {
        let (view, from) = (self.view, self.view.y as i32 - self.scroll as i32);
        let below = (view.y + view.height) as i32;
        let (top, end) = self.clips[at];
        let top = from.saturating_add(top).clamp(view.y as i32, below);
        let end = from.saturating_add(end).clamp(top, below);
        (top as u32, end as u32)
    }

    /// The box under a point that a drag of `dy` can move, and how far it is then scrolled.
    /// `to` is how far each is now.
    pub(crate) fn drag_box(&self, x: i32, y: i32, dy: i32, to: &[(Id, u32)]) -> Option<(Id, u32)> {
        if self.covered() {
            return None;
        }
        // The innermost comes last.
        (0..self.nodes.len()).rev().find_map(|at| {
            let (top, below) = self.seen_between(at);
            let area = self.blocks[at];
            let from = self.view.y as i32 + area.y as i32 - self.shift[at] - self.scroll as i32;
            let inside = x >= area.x as i32
                && x < (area.x + area.width) as i32
                && y >= from.max(top as i32)
                && y < (from + area.height as i32).min(below as i32);
            if !inside || !flex::scrolls(self.nodes[at]) {
                return None;
            }
            let now = self.offset(at, to);
            let moved = (i64::from(now) - i64::from(dy)).clamp(0, i64::from(most(self, at))) as u32;
            (moved != now).then_some((self.nodes[at].id, moved))
        })
    }
}
