//! What one of a grid of pictures looks like.

use super::item::{art, tick};
use super::text::{Line, line};
use crate::Rect;
use crate::design::{Shows, TextStyle, Tile, Units};
use rd_ui::skin::Brush;

pub(super) fn tile<M>(brush: &mut Brush, units: Units, area: Rect, tile: &Tile<M>) {
    let theme = brush.theme;
    let px = |u| units.px(u);
    theme.look.skin().card(brush, area);
    let window = Rect::new(
        area.x + px(6),
        area.y + px(6),
        area.width.saturating_sub(px(12)),
        area.height.saturating_sub(px(60)),
    );
    match &tile.shows {
        Shows::Image(picture) => picture.0.draw(brush.canvas, window),
        Shows::Art(picture) => {
            let middle = (window.x + window.width / 2, window.y + window.height / 2);
            art(brush, units, middle, picture, &tile.title);
        }
        Shows::Lines(lines) => {
            for (at, text) in (0u32..).zip(lines.iter().take(5)) {
                let y = window.y + at * px(18);
                let width = window.width.saturating_sub(px(12));
                let row = Rect::new(window.x + px(6), y, width, px(18));
                let words = Line {
                    text,
                    style: TextStyle::Caption,
                    strong: false,
                    colour: theme.muted,
                    centred: false,
                };
                line(brush, units, row, words);
            }
        }
    }
    let under = |up, height| {
        let y = area.y + area.height - px(up);
        let width = area.width.saturating_sub(px(20));
        Rect::new(area.x + px(10), y, width, px(height))
    };
    let name = Line {
        text: &tile.title,
        style: TextStyle::Detail,
        strong: true,
        colour: theme.text,
        centred: false,
    };
    line(brush, units, under(50, 24), name);
    let detail = Line {
        text: &tile.detail,
        style: TextStyle::Caption,
        strong: false,
        colour: theme.muted,
        centred: false,
    };
    line(brush, units, under(26, 20), detail);
    if let Some(on) = tile.selected {
        let corner = (area.x + area.width - px(18), area.y + px(18));
        tick(brush, units, corner, on);
    }
}
