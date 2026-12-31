//! The bars of a page: what stays where it is while the page scrolls.

use crate::Rect;
use crate::design::{Height, Measure, Page, TextStyle, Tone, Units};

pub(super) struct Chrome {
    pub(super) back: Option<Rect>,
    pub(super) actions: Vec<Rect>,
    pub(super) tabs: Vec<Rect>,
    pub(super) menu: Option<Rect>,
    pub(super) bar: Vec<Rect>,
    pub(super) rounds: Vec<Rect>,
    pub(super) dock: Option<Rect>,
    /// What is left for the page, which scrolls.
    pub(super) view: Rect,
    /// Where the keyboard begins.
    pub(super) above_keys: u32,
}

/// `keyboard` is how much of the bottom the keyboard covers.
pub(super) fn place<M>(
    page: &Page<M>,
    measure: &dyn Measure,
    units: Units,
    keyboard: u32,
) -> Chrome {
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
    // A page with no name and nothing for the bar gives the room to what is on it.
        let bare = page.title.is_empty() && page.back.is_none() && page.actions.is_empty();
        let under = area.y + px(if bare && !page.side { 32 } else { 80 });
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
    let menu =
        (page.side && page.back.is_none()).then(|| Rect::new(left + px(8), top, px(40), px(40)));
    let under = if tabs.is_empty() {
        under
    } else {
        under + px(48)
    };
    let (x, inner) = (left + px(12), width.saturating_sub(px(24)));
    let mut bottom = (area.y + area.height).saturating_sub(keyboard);
    let above_keys = bottom;
    let count = page.bar.len() as u32;
    // With symbols the bar is taller, and floats clear of the edges.
    let (tall, room, edge) = if page.symbols.is_empty() {
        (px(52), px(68), 0)
    } else {
        (px(68), px(84), px(4))
    };
    let bar: Vec<Rect> = (0..count)
        .map(|at| {
            let wide = (inner - edge * 2) / count;
            let y = bottom.saturating_sub(tall + px(8));
            Rect::new(x + edge + at * wide, y, wide, tall)
        })
        .collect();
    if count > 0 {
        bottom = bottom.saturating_sub(room);
    }
    let sizes: Vec<u32> = page
        .rounds
        .iter()
        .map(|(.., tone)| if *tone == Tone::Usual { px(72) } else { px(56) })
        .collect();
    let gap = px(24);
    let all = sizes.iter().sum::<u32>() + gap * (sizes.len() as u32).saturating_sub(1);
    let mut from = x + inner.saturating_sub(all) / 2;
    let row = bottom.saturating_sub(px(88));
    let rounds: Vec<Rect> = sizes
        .iter()
        .map(|&side| {
            let at = Rect::new(from, row + (px(72) - side) / 2, side, side);
            from += side + gap;
            at
        })
        .collect();
    if !rounds.is_empty() {
        bottom = row.saturating_sub(px(8));
    }
    let dock = page.dock.as_ref().map(|drawing| {
        let tall = match drawing.height {
            Height::Units(units) => px(units),
            Height::Fill => px(72),
        };
        bottom = bottom.saturating_sub(tall + px(8));
        Rect::new(x, bottom, inner, tall)
    });
    let view = Rect::new(area.x, under, area.width, bottom.saturating_sub(under));

    Chrome {
        back,
        actions,
        tabs,
        menu,
        bar,
        rounds,
        dock,
        view,
        above_keys,
    }
}
