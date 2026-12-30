//! What is laid over the parts: the sheet's ground, fading, scroll marks and the light under
//! a finger.

use super::Placed;
use crate::design::paint::block::FADED;
use crate::design::{Block, Layout};
use crate::{Rect, Screen};
use std::ops::Range;

impl<M: Clone> Layout<'_, M> {
    /// Dims the page, and lays the sheet's ground over it.
    pub(super) fn lay_sheet(&self, screen: &mut Screen, sheet: Placed) {
        screen.canvas.round(self.view, 0.0, 0, 150);
        let area = sheet.area;
        let shown = Rect::new(area.x, sheet.y.max(0) as u32, area.width, area.height);
        let round = self.units.px(16) as f32;
        let theme = screen.theme;
        screen.canvas.round(shown, round, theme.bottom, 255);
        screen
            .canvas
            .round(shown, round, theme.card, theme.card_alpha);
    }

    /// What goes over the blocks of `of` once they are drawn.
    pub(super) fn finish(&self, screen: &mut Screen, of: Range<usize>) {
        self.fade(screen, of.clone());
        for mark in of.filter_map(|at| self.box_mark(at)) {
            let round = mark.width as f32 / 2.0;
            let colour = screen.theme.muted;
            screen.canvas.round(mark, round, colour, 160);
        }
    }

    /// Fades what cannot be used, over what was drawn of it.
    fn fade(&self, screen: &mut Screen, of: Range<usize>) {
        for at in of {
            if !self.nodes[at].style.disabled {
                continue;
            }
            if let Some(shown) = self.showing(at) {
                let under = screen.theme.bottom;
                screen.canvas.round(shown, 0.0, under, FADED);
            }
        }
    }

    /// Lights a group under a finger, over what it holds.
    pub(super) fn light(&self, screen: &mut Screen, pressed: Option<(usize, usize)>) {
        let Some((at, _)) = pressed else {
            return;
        };
        if !matches!(self.nodes[at].block, Block::Group { .. }) {
            return;
        }
        if let Some(shown) = self.showing(at) {
            let round = self.units.px(12) as f32;
            screen.canvas.round(shown, round, screen.theme.text, 28);
        }
    }

    /// The part of the screen the block `at` covers.
    fn showing(&self, at: usize) -> Option<Rect> {
        let area = self.blocks[at];
        let y = self.view.y as i32 + area.y as i32 - self.shift[at] - self.scroll as i32;
        let (top, below) = self.seen_between(at);
        let from = y.max(top as i32);
        let to = (y + area.height as i32).min(below as i32);
        (to > from).then(|| Rect::new(area.x, from as u32, area.width, (to - from) as u32))
    }
}
