//! What a row looks like.

use super::block::FADED;
use super::text::Line;
use super::text::line;
use super::text::paragraph;
use crate::Rect;
use crate::design::Accessory;
use crate::design::Art;
use crate::design::Item;
use crate::design::TextStyle;
use crate::design::Units;
use crate::design::icon::{self, Icon};
use rd_ui::Ink;
use rd_ui::quick::{self, Symbol};
use rd_ui::skin::Brush;
use rd_ui::skin::Skin;

pub(super) fn art(brush: &mut Brush, units: Units, (x, y): (u32, u32), art: &Art, name: &str) {
    let theme = brush.theme;
    let radius = units.px(16);
    let square = Rect::new(x - radius, y - radius, radius * 2, radius * 2);
    match art {
        Art::Symbol(glyph, colour) => {
            let style = theme.icon_style(*colour);
            if let Some(border) = style.border {
                brush.canvas.circle(x, y, radius, border);
                let inside = radius.saturating_sub(units.px(1));
                brush.canvas.circle(x, y, inside, style.tile);
            } else {
                brush.canvas.circle(x, y, radius, style.tile);
            }
            brush.canvas.glyph(
                (theme.pack, *glyph),
                (x, y),
                radius * 2,
                style.ink,
                style.tile,
            );
        }
        Art::App(app) => brush
            .canvas
            .app_icon(brush.fonts, &theme, *app, name, square),
        Art::Tag(letters, colour) => {
            brush
                .canvas
                .round(square, radius as f32 / 2.0, *colour, 255);
            let words = Line {
                text: letters,
                style: TextStyle::Caption,
                strong: true,
                colour: 0xFF_FFFF,
                centred: true,
            };
            line(brush, units, square, words);
        }
        Art::Folder(colour) => {
            let part = |x, y, width, height| {
                let (x, y) = (square.x + units.px(x), square.y + units.px(y));
                Rect::new(x, y, units.px(width), units.px(height))
            };
            let round = units.px(3) as f32;
            brush.canvas.round(part(3, 6, 12, 8), round, *colour, 255);
            brush.canvas.round(part(3, 10, 26, 17), round, *colour, 255);
        }
        Art::Wifi(reach, locked) => {
            let (width, height) = brush.canvas.size();
            let mut ink = Ink::new(width, height);
            let side = units.px(24);
            quick::signal(brush.canvas, &mut ink, (x, y), side, *reach, theme.text);
            if *locked {
                let corner = (x + units.px(10), y + units.px(7));
                Symbol::Lock.draw(brush.canvas, &mut ink, corner, units.px(14), theme.text);
            }
        }
        Art::Image(picture) => picture.0.draw(brush.canvas, square),
    }
}

/// The mark of what is chosen, or could be.
pub(super) fn tick(brush: &mut Brush, units: Units, (x, y): (u32, u32), on: bool) {
    let theme = brush.theme;
    let ring = if on { theme.accent } else { theme.muted };
    brush.canvas.circle(x, y, units.px(11), ring);
    let inside = if on { theme.on_accent } else { theme.bottom };
    let radius = units.px(if on { 4 } else { 9 });
    brush.canvas.circle(x, y, radius, inside);
}

pub(super) fn item<M>(
    brush: &mut Brush,
    skin: &dyn Skin,
    units: Units,
    area: Rect,
    item: &Item<M>,
    detail: &[String],
    (pressed, carded): (bool, bool),
) {
    let theme = brush.theme;
    let px = |u| units.px(u);
    // A row in a card is part of it.
    if !carded {
        skin.card(brush, area);
    }
    if pressed {
        skin.pressed(brush, area);
    }
    // The words and what goes with them sit in the first 56 units; a bar goes under.
    let middle = area.y + px(28);
    let mut x = area.x + px(16);
    if let Some(picture) = &item.art {
        art(
            brush,
            units,
            (area.x + px(28), middle),
            picture,
            &item.title,
        );
        x = area.x + px(56);
    }
    let room = item.words_width(units, area.width);
    let title = Line {
        text: &item.title,
        style: TextStyle::Body,
        strong: false,
        colour: if item.marked {
            theme.accent
        } else {
            theme.text
        },
        centred: false,
    };
    if detail.is_empty() {
        line(brush, units, Rect::new(x, area.y, room, px(56)), title);
    } else {
        let top = Rect::new(x, area.y + px(6), room, px(26));
        line(brush, units, top, title);
        let under = Rect::new(x, area.y + px(31), room, area.height);
        paragraph(brush, units, under, detail, 20, |text| Line {
            text,
            style: TextStyle::Caption,
            strong: false,
            colour: theme.muted,
            centred: false,
        });
    }
    let mut end = area.x + area.width - px(16);
    if item.movable.is_some() {
        for line in 0..3 {
            let at = Rect::new(end - px(24), middle - px(7) + line * px(6), px(20), px(2));
            brush.canvas.round(at, px(1) as f32, theme.muted, 255);
        }
        end -= px(48);
    }
    if let Some(on) = item.selected {
        tick(brush, units, (end - px(12), middle), on);
    }
    if !item.value.is_empty() {
        let side = px(14);
        let mark = Rect::new(end - side, middle - side / 2, side, side);
        // The mark says that there is something to choose.
        let after = if item.tap.is_some() {
            icon::draw(brush.canvas, mark, side, Icon::Next, theme.muted);
            px(24)
        } else {
            0
        };
        let size = units.text(skin.design().size(TextStyle::Detail));
        let wide = brush.fonts.regular.width(&item.value, size).min(px(168));
        let at = Rect::new(end - after - wide, area.y, wide, px(56));
        let words = Line {
            text: &item.value,
            style: TextStyle::Detail,
            strong: false,
            colour: theme.muted,
            centred: false,
        };
        line(brush, units, at, words);
    }
    match item.accessory {
        Accessory::None => {}
        Accessory::Switch(on) => {
            let track = Rect::new(end - px(48), middle - px(14), px(48), px(28));
            skin.switch(brush, track, on);
        }
        Accessory::Check(on) => {
            let square = Rect::new(end - px(24), middle - px(12), px(24), px(24));
            skin.checkbox(brush, square, on);
        }
        Accessory::Radio(on) => {
            let square = Rect::new(end - px(22), middle - px(11), px(22), px(22));
            skin.radio(brush, square, on);
        }
    }
    if let Some(done) = item.progress {
        let track = Rect::new(
            area.x + px(16),
            area.y + area.height - px(16),
            area.width.saturating_sub(px(32)),
            px(7),
        );
        skin.bar(brush, track, done, theme.accent, 0);
    }
    if !item.enabled {
        let radius = units.px(12) as f32;
        brush.canvas.round(area, radius, theme.bottom, FADED);
    }
}
