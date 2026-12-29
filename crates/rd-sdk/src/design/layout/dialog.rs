//! Where the parts of a question go.

use super::lines;
use crate::Rect;
use crate::design::{Dialog, Measure, TextStyle, Units};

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

fn area_top(units: Units) -> u32 {
    units.area.y
}
