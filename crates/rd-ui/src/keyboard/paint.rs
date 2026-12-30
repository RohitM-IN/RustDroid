//! What the keys look like.

use super::keys::Key;
use super::keys::Look;
use super::keys::Shift;
use super::keys::keys;
use crate::Canvas;
use crate::Fonts;
use crate::Rect;
use crate::theme::Theme;
use rd_interfaces::device::sized;
use rd_interfaces::device::sizedf;
use rd_interfaces::window::Keys;

pub(super) fn label(look: Look, key: Key) -> String {
    match key {
        Key::Char(c) => c.to_string(),
        Key::Space => "space".into(),
        Key::Delete => "delete".into(),
        Key::Enter => match look.kind {
            Keys::Search => "search",
            Keys::Send => "send",
            _ => "enter",
        }
        .into(),
        Key::Copy => "copy".into(),
        Key::Paste => "paste".into(),
        Key::Cut => "cut".into(),
        Key::Shift => match (look.symbols, look.shift) {
            (false, Shift::Locked) => "caps",
            (false, _) => "shift",
            (true, Shift::Off) => "=\\<",
            (true, _) => "?123",
        }
        .into(),
        Key::Layer => if look.symbols { "ABC" } else { "?123" }.into(),
    }
}

/// Draws a key's label in the middle of it.
pub(super) fn write(canvas: &mut Canvas, fonts: &Fonts, area: Rect, label: &str, colour: u32) {
    let size = if label.chars().count() == 1 {
        sizedf(34.0)
    } else {
        sizedf(26.0)
    };
    let x = area.x + area.width.saturating_sub(fonts.regular.width(label, size)) / 2;
    canvas.text(&fonts.regular, label, x, area.y + sized(24), size, colour);
}

/// Draws every key, `key` on `card` colour. Keys that are on are in the accent colour.
pub fn draw(
    canvas: &mut Canvas,
    fonts: &Fonts,
    top: u32,
    look: Look,
    card: (u32, u8),
    theme: Theme,
) {
    for (area, key) in keys(top, look) {
        let on =
            key == Key::Enter || (key == Key::Shift && !look.symbols && look.shift != Shift::Off);
        let (fill, colour) = if on {
            ((theme.accent, 255), theme.on_accent)
        } else {
            (card, theme.text)
        };
        canvas.round(area, sizedf(16.0), fill.0, fill.1);
        write(canvas, fonts, area, &label(look, key), colour);
    }
}
