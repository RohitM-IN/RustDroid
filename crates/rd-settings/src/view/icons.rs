//! The pictures beside rows: the system's icons, in circles for the sections.

use rd_settings_kit::Icon;
use rd_ui::icons::Glyph;
use rd_ui::theme::Theme;
use rd_ui::{Canvas, Fonts, Ink, Rect};

/// Of the circle.
const RADIUS: u32 = 32;

/// Draws an icon centred on `x`, `y`. `title` gives an application without a symbol its initial.
pub(super) fn draw(
    canvas: &mut Canvas,
    fonts: &Fonts,
    theme: &Theme,
    icon: Icon,
    title: &str,
    x: u32,
    y: u32,
) {
    let (glyph, colour) = match icon {
        Icon::None => return,
        Icon::Network => (Glyph::Network, Glyph::Network.colour()),
        Icon::Apps => (Glyph::Packages, 0x2F_9E6B),
        Icon::Privacy => (Glyph::Vault, Glyph::Vault.colour()),
        Icon::Storage => (Glyph::Files, 0xC2_417A),
        Icon::Display => (Glyph::Weather, 0xD9_5B35),
        Icon::Time => (Glyph::Clock, Glyph::Clock.colour()),
        Icon::About => (Glyph::Info, 0x6A_6478),
        Icon::Battery => (Glyph::Tally, 0x2F_9E6B),
        Icon::Sensors => (Glyph::Maps, Glyph::Maps.colour()),
        Icon::App(app) => {
            let side = RADIUS * 2;
            let area = Rect::new(x - RADIUS, y - RADIUS, side, side);
            canvas.app_icon(fonts, theme, app, title, area);
            return;
        }
    };
    let style = theme.icon_style(colour);
    if let Some(border) = style.border {
        canvas.circle(x, y, RADIUS, border);
        canvas.circle(x, y, RADIUS - 2, style.tile);
    } else {
        canvas.circle(x, y, RADIUS, style.tile);
    }
    canvas.glyph(glyph, (x, y), RADIUS * 2, style.ink, style.tile);
}

/// The sign for search. `behind` is the colour around it, which shows through its ring.
pub(super) fn magnifier(canvas: &mut Canvas, x: u32, y: u32, colour: u32, behind: u32) {
    canvas.circle(x - 3, y - 3, 13, colour);
    canvas.circle(x - 3, y - 3, 9, behind);
    let (width, height) = canvas.size();
    let (x, y) = (x as i32, y as i32);
    canvas.line(
        &mut Ink::new(width, height),
        (x + 6, y + 6),
        (x + 13, y + 13),
        2,
        colour,
    );
}
