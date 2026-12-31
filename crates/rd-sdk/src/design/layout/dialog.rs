//! Where the parts of a question go.

use super::{Layout, lines};
use crate::Rect;
use crate::design::{Block, Dialog, Measure, TextStyle, Units};

pub(in crate::design) struct DialogAt {
    pub(in crate::design) panel: Rect,
    pub(in crate::design) title: Rect,
    /// The explanation, one line to an area.
    pub(in crate::design) text: Vec<(Rect, String)>,
    pub(in crate::design) input: Option<Rect>,
    pub(in crate::design) progress: Option<Rect>,
    pub(in crate::design) cancel: Rect,
    pub(in crate::design) choices: Vec<Rect>,
}

impl DialogAt {
    /// Over the bottom of the screen, above `bottom`, as tall as what is in it.
    pub(super) fn new<M>(
        dialog: &Dialog<M>,
        units: Units,
        measure: &dyn Measure,
        (x, width): (u32, u32),
        bottom: u32,
    ) -> Self {
        let px = |u| units.px(u);
        if dialog.popup.is_some() {
            return Self::popup(dialog.choices.len() as u32, units, (x, width));
        }
        let inside = width.saturating_sub(px(40));
        let mut text = if dialog.text.is_empty() {
            Vec::new()
        } else {
            lines(measure, &dialog.text, TextStyle::Detail, inside)
        };
        let stacked = dialog.choices.len() != 1;
        let buttons = if stacked {
            (dialog.choices.len() as u32 + 1) * px(56)
        } else {
            px(56)
        };
        let input = dialog.input.as_ref().map_or(0, |_| px(64));
        let bar = dialog.progress.map_or(0, |_| px(24));
        let fixed = px(16 + 32 + 12) + bar + input + buttons + px(16);
        // What does not fit on the screen is left off the end of the explanation.
        let room = bottom.saturating_sub(area_top(units) + fixed + px(24)) / px(22).max(1);
        if text.len() > room as usize {
            text.truncate(room as usize);
            if let Some(last) = text.last_mut() {
                last.push('…');
            }
        }
        let height = fixed + text.len() as u32 * px(22);
        let y = bottom.saturating_sub(height + px(12));
        let panel = Rect::new(x, y, width, height);
        let row = |y, height| Rect::new(x + px(20), y, inside, height);
        let title = row(y + px(16), px(32));
        let mut down = y + px(60);
        let text = text
            .into_iter()
            .map(|line| {
                let at = row(down, px(22));
                down += px(22);
                (at, line)
            })
            .collect();
        let progress = dialog.progress.map(|_| {
            let at = row(down + px(8), px(8));
            down += px(24);
            at
        });
        let input = dialog.input.as_ref().map(|_| {
            let at = Rect::new(x + px(16), down + px(8), width - px(32), px(52));
            down += px(64);
            at
        });
        down += px(8);
        let across = width.saturating_sub(px(32));
        let button = |y| Rect::new(x + px(16), y, across, px(48));
        let (cancel, choices) = if stacked {
            let choices = (0..dialog.choices.len() as u32)
                .map(|at| button(down + at * px(56)))
                .collect();
            (button(down + dialog.choices.len() as u32 * px(56)), choices)
        } else {
            let half = width.saturating_sub(px(44)) / 2;
            let cancel = Rect::new(x + px(16), down, half, px(48));
            let confirm = Rect::new(x + px(28) + half, down, half, px(48));
            (cancel, vec![confirm])
        };
        Self {
            panel,
            title,
            text,
            input,
            progress,
            cancel,
            choices,
        }
    }
}

impl DialogAt {
    /// A drop-down of `count` rows at the top right.
    fn popup(count: u32, units: Units, (x, width): (u32, u32)) -> Self {
        let px = |u| units.px(u);
        let wide = px(200).min(width);
        let left = (x + width).saturating_sub(wide + px(8));
        let top = units.area.y + px(24);
        let choices = (0..count)
            .map(|at| Rect::new(left, top + px(8) + at * px(52), wide, px(52)))
            .collect();
        let none = Rect::new(0, 0, 0, 0);
        Self {
            panel: Rect::new(left, top, wide, count * px(52) + px(16)),
            title: none,
            text: Vec::new(),
            input: None,
            progress: None,
            cancel: none,
            choices,
        }
    }

    /// Moves a drop-down so that it hangs from `row`, or stands over it where there is no
    /// room below, above `bottom`.
    pub(super) fn hang(&mut self, row: Rect, bottom: u32, units: Units) {
        let gap = units.px(8);
        let tall = self.panel.height;
        let below = row.y + units.px(44);
        let top = if below + tall + gap <= bottom {
            below
        } else {
            (row.y + units.px(12)).saturating_sub(tall)
        };
        let left = (row.x + row.width).saturating_sub(self.panel.width + gap);
        let (from_x, from_y) = (self.panel.x, self.panel.y);
        for area in std::iter::once(&mut self.panel).chain(&mut self.choices) {
            area.x = area.x + left - from_x;
            area.y = area.y + top - from_y;
        }
    }
}

fn area_top(units: Units) -> u32 {
    units.area.y
}

impl<M: Clone> Layout<'_, M> {
    /// Puts a drop-down under the row it is for.
    pub(super) fn hung(mut self) -> Self {
        let Some(title) = self.page.dialog.as_ref().and_then(|d| d.popup.as_ref()) else {
            return self;
        };
        let found = self.nodes.iter().position(|node| match &node.block {
            Block::Item(item) => item.title == *title,
            _ => false,
        });
        if let (Some(at), Some(dialog)) = (found, &mut self.dialog) {
            let area = self.blocks[at];
            let y = i64::from(self.view.y + area.y)
                - i64::from(self.shift[at])
                - i64::from(self.scroll);
            let row = Rect::new(area.x, y.max(0) as u32, area.width, area.height);
            dialog.hang(row, self.view.y + self.view.height, self.units);
        }
        self
    }
}
