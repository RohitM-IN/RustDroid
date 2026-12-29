//! Shapes and text drawn on more than one screen.

use crate::Kind;
use rd_sdk::{Canvas, Font, Rect, Screen, Theme};

pub(super) fn kind_colour(kind: Kind) -> u32 {
    match kind {
        Kind::Folder => 0xF0_A030,
        Kind::Picture => 0xD9_467A,
        Kind::Text => 0x2F_7DD1,
        Kind::Archive => 0x8B_5CF6,
        Kind::Other => 0x6B_7285,
    }
}

/// A folder filling the middle of `area`.
pub(super) fn folder_mark(canvas: &mut Canvas, area: Rect, rgb: u32) {
    let unit = |part: u32| area.width * part / 76;
    let tab = Rect::new(area.x + unit(16), area.y + unit(20), unit(22), unit(16));
    canvas.round(tab, unit(6) as f32, rgb, 255);
    let body = Rect::new(area.x + unit(16), area.y + unit(27), unit(44), unit(30));
    canvas.round(body, unit(7) as f32, rgb, 255);
}

/// A raised panel.
pub(super) fn surface(canvas: &mut Canvas, area: Rect, theme: Theme) {
    if theme.is_light() {
        canvas.shadow(area, 40.0, 28, 20);
    }
    canvas.round(area, 40.0, theme.card, theme.card_alpha);
}

/// A panel over everything else.
pub(super) fn raised(canvas: &mut Canvas, area: Rect, theme: Theme) {
    canvas.shadow(area, 48.0, 48, 110);
    canvas.round(area, 48.0, theme.bottom, 255);
    canvas.round(area, 48.0, theme.card, theme.card_alpha);
}

/// A rounded panel shading from one colour to another, corner to corner.
pub(super) fn shaded(canvas: &mut Canvas, area: Rect, from: u32, to: u32) {
    const RADIUS: f32 = 48.0;
    canvas.shadow(area, RADIUS, 36, 40);
    let mix = |a: u32, b: u32, part: f32| {
        let channel = |shift: u32| {
            let (a, b) = ((a >> shift & 0xFF) as f32, (b >> shift & 0xFF) as f32);
            ((a + (b - a) * part) as u32) << shift
        };
        channel(16) | channel(8) | channel(0)
    };
    // How far past the straight edges a pixel is, along one side.
    let past = |at: u32, length: u32| {
        let at = at as f32 + 0.5;
        (RADIUS - at).max(at - (length as f32 - RADIUS)).max(0.0)
    };
    for y in 0..area.height {
        for x in 0..area.width {
            let part = (x + y) as f32 / (area.width + area.height) as f32;
            let corner = past(x, area.width).hypot(past(y, area.height));
            let cover = (RADIUS + 0.5 - corner).clamp(0.0, 1.0);
            if cover > 0.0 {
                let (x, y) = (area.x + x, area.y + y);
                let mut colour = mix(from, to, part);
                if cover < 1.0 {
                    colour = mix(canvas.colour_at(x, y), colour, cover);
                }
                canvas.fill(Rect::new(x, y, 1, 1), colour);
            }
        }
    }
}

/// `text`, cut short if it is wider than `width`.
pub(super) fn fit(font: &Font, text: &str, width: u32, size: f32) -> String {
    if font.width(text, size) <= width {
        return text.to_owned();
    }
    let mut kept = text.to_owned();
    while !kept.is_empty() && font.width(&format!("{kept}\u{2026}"), size) > width {
        kept.pop();
    }
    format!("{kept}\u{2026}")
}

/// A line of text centred in `area`.
pub(super) fn label(canvas: &mut Canvas, font: &Font, text: &str, area: Rect, size: f32, rgb: u32) {
    let text = fit(font, text, area.width.saturating_sub(16), size);
    let x = area.x + area.width.saturating_sub(font.width(&text, size)) / 2;
    let y = area.y + area.height.saturating_sub(size as u32 * 6 / 5) / 2;
    canvas.text(font, &text, x, y, size, rgb);
}

/// A filled button.
pub(super) fn button(
    screen: &mut Screen<'_>,
    area: Rect,
    text: &str,
    fill: u32,
    alpha: u8,
    ink: u32,
) {
    let radius = area.height as f32 / 2.0;
    screen.canvas.round(area, radius, fill, alpha);
    label(screen.canvas, &screen.fonts.semibold, text, area, 30.0, ink);
}
