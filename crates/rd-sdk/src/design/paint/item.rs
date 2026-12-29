//! What a row looks like.

use super::text::Line;
use super::text::line;
use crate::Rect;
use crate::design::Accessory;
use crate::design::Art;
use crate::design::Item;
use crate::design::TextStyle;
use crate::design::Units;
use rd_ui::skin::Brush;
use rd_ui::skin::Skin;

pub(super) fn art(brush: &mut Brush, units: Units, (x, y): (u32, u32), art: Art, name: &str) {
    let theme = brush.theme;
    let radius = units.px(16);
    match art {
        Art::Symbol(glyph, colour) => {
            let style = theme.icon_style(colour);
            if let Some(border) = style.border {
                brush.canvas.circle(x, y, radius, border);
                brush.canvas.circle(x, y, radius - 2, style.tile);
            } else {
                brush.canvas.circle(x, y, radius, style.tile);
            }
            brush
                .canvas
                .glyph(glyph, (x, y), radius * 2, style.ink, style.tile);
        }
        Art::App(app) => {
            let area = Rect::new(x - radius, y - radius, radius * 2, radius * 2);
            brush.canvas.app_icon(brush.fonts, &theme, app, name, area);
        }
    }
}

pub(super) fn item<M>(
    brush: &mut Brush,
    skin: &dyn Skin,
    units: Units,
    area: Rect,
    item: &Item<M>,
    pressed: bool,
) {
    let theme = brush.theme;
    let px = |u| units.px(u);
    skin.card(brush, area);
    if pressed {
        skin.pressed(brush, area);
    }
    // The words and what goes with them sit in the first 56 units; a bar goes under.
    let middle = area.y + px(28);
    let mut x = area.x + px(16);
    if let Some(picture) = item.art {
        art(
            brush,
            units,
            (area.x + px(28), middle),
            picture,
            &item.title,
        );
        x = area.x + px(56);
    }
    let taken = match item.accessory {
        Accessory::None => px(16),
        _ => px(76),
    };
    let room = (area.x + area.width).saturating_sub(x + taken);
    let title = Line {
        text: &item.title,
        style: TextStyle::Body,
        strong: false,
        colour: theme.text,
        centred: false,
    };
    if item.detail.is_empty() {
        line(brush, units, Rect::new(x, area.y, room, px(56)), title);
    } else {
        line(
            brush,
            units,
            Rect::new(x, area.y + px(6), room, px(26)),
            title,
        );
        let detail = Line {
            text: &item.detail,
            style: TextStyle::Caption,
            strong: false,
            colour: theme.muted,
            centred: false,
        };
        line(
            brush,
            units,
            Rect::new(x, area.y + px(31), room, px(20)),
            detail,
        );
    }
    let end = area.x + area.width - px(16);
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
            area.y + px(56),
            area.width.saturating_sub(px(32)),
            px(7),
        );
        skin.bar(brush, track, done, theme.accent, 0);
    }
}
