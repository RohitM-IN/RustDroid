//! Parts of a quick settings panel: grouped cards, round buttons, square tiles, tall sliders and
//! a short message. Colours are the theme's and corners the look's, so any screen can use them.

mod symbols;

pub use symbols::{Symbol, signal};

use crate::theme::Theme;
use crate::{Canvas, Fonts, Ink, Rect, centred};
use rd_interfaces::device::{sized, sizedf};

/// The wallpaper, soft enough that see-through cards stand out on it. Slow to draw: keep it.
pub fn backdrop(canvas: &mut Canvas, theme: &Theme) {
    let (width, height) = canvas.size();
    canvas.gradient(theme.top, theme.bottom);
    let alpha = theme.glow_alpha;
    canvas.glow((width as i32, 0), width * 3 / 4, theme.cool, alpha);
    canvas.glow((0, (height / 2) as i32), width * 3 / 4, theme.warm, alpha);
}

/// The see-through ground that related controls share.
pub fn card(canvas: &mut Canvas, theme: &Theme, area: Rect) {
    let radius = theme.look.skin().design().panel_radius;
    canvas.round(area, sizedf(radius), theme.card, theme.card_alpha);
}

/// The square of `side` about a point, as a finger or a drawing needs it.
pub fn square((x, y): (u32, u32), side: u32) -> Rect {
    Rect::new(
        x.saturating_sub(side / 2),
        y.saturating_sub(side / 2),
        side,
        side,
    )
}

/// A round button, filled with the accent when what it stands for is on.
pub fn disc(
    canvas: &mut Canvas,
    ink: &mut Ink,
    theme: &Theme,
    area: Rect,
    symbol: Symbol,
    on: bool,
) {
    let radius = area.width as f32 / 2.0;
    let colour = if on {
        canvas.round(area, radius, theme.accent, 255);
        theme.on_accent
    } else {
        canvas.round(area, radius, theme.text, 30);
        theme.text
    };
    let centre = (area.x + area.width / 2, area.y + area.height / 2);
    symbol.draw(canvas, ink, centre, area.width * 3 / 5, colour);
}

/// A square tile with its name under it.
pub fn tile(
    canvas: &mut Canvas,
    fonts: &Fonts,
    ink: &mut Ink,
    theme: &Theme,
    area: Rect,
    (symbol, name): (Symbol, &str),
    on: bool,
) {
    let colour = if on {
        canvas.round(area, sizedf(36.0), theme.accent, 255);
        theme.on_accent
    } else {
        canvas.round(area, sizedf(36.0), theme.card, theme.card_alpha);
        theme.text
    };
    let middle = area.x + area.width / 2;
    let centre = (middle, area.y + area.height / 2);
    symbol.draw(canvas, ink, centre, area.width / 2, colour);
    let top = area.y + area.height + sized(10);
    centred(
        canvas,
        &fonts.regular,
        name,
        middle,
        top,
        sizedf(22.0),
        theme.text,
    );
}

/// The level, in percent, that a finger at `y` asks of a slider in `area`.
pub fn level(area: Rect, y: i32) -> u8 {
    let up = i64::from(area.y + area.height) - i64::from(y);
    (up * 100 / i64::from(area.height.max(1))).clamp(0, 100) as u8
}

/// A tall slider, filled from the bottom up to `percent`, with its symbol at the foot.
pub fn slider(
    canvas: &mut Canvas,
    ink: &mut Ink,
    theme: &Theme,
    area: Rect,
    percent: u8,
    symbol: Symbol,
) {
    card(canvas, theme, area);
    let radius = sizedf(theme.look.skin().design().panel_radius);
    let filled = area.height * u32::from(percent.min(100)) / 100;
    if filled > 0 {
        let fill = Rect::new(area.x, area.y + area.height - filled, area.width, filled);
        canvas.round(fill, radius.min(filled as f32 / 2.0), theme.accent, 255);
    }
    let colour = if filled > sized(64) {
        theme.on_accent
    } else {
        theme.text
    };
    let centre = (area.x + area.width / 2, area.y + area.height - sized(46));
    symbol.draw(canvas, ink, centre, sized(46), colour);
}

/// A short message over everything, centred at height `y`.
pub fn toast(canvas: &mut Canvas, fonts: &Fonts, theme: &Theme, message: &str, y: u32) {
    let size = sizedf(26.0);
    let width = fonts.semibold.width(message, size) + sized(72);
    let middle = canvas.size().0 / 2;
    let area = Rect::new(middle.saturating_sub(width / 2), y, width, sized(72));
    canvas.round(area, sizedf(36.0), theme.text, 255);
    let top = y + sized(22);
    centred(
        canvas,
        &fonts.semibold,
        message,
        middle,
        top,
        size,
        theme.top,
    );
}
