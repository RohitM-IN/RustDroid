//! Drawing the blocks of the list: titles, headings and rows.

use super::colours::Colours;
use super::layout::{Block, ROW};
use super::{fit, icons, view_width};
use rd_settings_kit::{Control, Icon, Row};
use rd_ui::theme::Theme;
use rd_ui::{Canvas, Fonts, Rect};

/// A rectangle whose top and bottom corners may be rounded differently.
fn grouped(canvas: &mut Canvas, area: Rect, first: bool, last: bool, colour: u32) {
    let radius = |end| if end { 32.0 } else { 8.0 };
    // Each part reaches far enough past the middle to cover the other's rounded corners.
    let part = area.height / 2 + 32;
    canvas.round(
        Rect::new(area.x, area.y, area.width, part),
        radius(first),
        colour,
        255,
    );
    let low = Rect::new(area.x, area.y + area.height - part, area.width, part);
    canvas.round(low, radius(last), colour, 255);
}

fn draw_row(
    canvas: &mut Canvas,
    fonts: &Fonts,
    colours: Colours,
    row: &Row,
    (first, last): (bool, bool),
    pressed: bool,
) {
    let theme = colours.theme;
    let card = if pressed {
        colours.pressed
    } else {
        colours.card
    };
    let (_, height) = canvas.size();
    let area = Rect::new(0, 0, view_width(), height);
    grouped(canvas, area, first, last, card);

    let mut left = 32;
    if row.icon != Icon::None {
        icons::draw(canvas, fonts, &theme, row.icon, &row.title, 56, ROW / 2);
        left = 112;
    }
    let taken = if row.control == Control::None {
        24
    } else {
        136
    };
    let room = view_width() - left - taken;
    let top = if row.subtitle.is_empty() { 36 } else { 18 };
    let title = fit(&fonts.regular, &row.title, 32.0, room);
    canvas.text(&fonts.regular, &title, left, top, 32.0, theme.text);
    let subtitle = fit(&fonts.regular, &row.subtitle, 24.0, room);
    canvas.text(&fonts.regular, &subtitle, left, 64, 24.0, theme.muted);

    draw_control(canvas, colours, row.control, card);
    if let Some(bar) = row.bar {
        draw_bar(canvas, theme, bar);
    }
}

/// The switch or radio button at the right end of a row, if it has one.
fn draw_control(canvas: &mut Canvas, colours: Colours, control: Control, card: u32) {
    let theme = colours.theme;
    let (right, middle) = (view_width() - 64, ROW / 2);
    match control {
        Control::None => {}
        Control::Radio(chosen) => {
            let ring = if chosen { theme.accent } else { theme.muted };
            canvas.circle(right, middle, 22, ring);
            canvas.circle(right, middle, 18, card);
            if chosen {
                canvas.circle(right, middle, 11, theme.accent);
            }
        }
        Control::Switch(on) => {
            let track = Rect::new(right - 68, middle - 28, 100, 56);
            if on {
                canvas.round(track, 28.0, theme.accent, 255);
                canvas.circle(track.x + 72, middle, 22, theme.on_accent);
            } else {
                canvas.round(track, 28.0, theme.muted, 255);
                let inner = Rect::new(track.x + 4, track.y + 4, 92, 48);
                canvas.round(inner, 24.0, card, 255);
                canvas.circle(track.x + 28, middle, 14, theme.muted);
            }
        }
    }
}

/// How much of something is used.
fn draw_bar(canvas: &mut Canvas, theme: Theme, (used, total): (u64, u64)) {
    let width = view_width() - 64;
    let filled = u128::from(used) * u128::from(width) / u128::from(total.max(1));
    let filled = (filled as u32).clamp(14, width);
    let track = Rect::new(32, 112, width, 14);
    canvas.round(track, 7.0, theme.muted, 60);
    canvas.round(Rect::new(32, 112, filled, 14), 7.0, theme.accent, 255);
}

/// Draws one block of the list on a canvas of its own size.
pub(super) fn draw_block(
    fonts: &Fonts,
    colours: Colours,
    block: &Block,
    height: u32,
    pressed: bool,
) -> Canvas {
    let theme = colours.theme;
    let mut canvas = Canvas::new(view_width(), height);
    canvas.fill(Rect::new(0, 0, view_width(), height), colours.page);
    match block {
        Block::Title(title) => {
            let title = fit(&fonts.semibold, title, 56.0, view_width() - 32);
            canvas.text(&fonts.semibold, &title, 16, 32, 56.0, theme.text);
        }
        Block::SearchBar => {
            let card = if pressed {
                colours.pressed
            } else {
                colours.card
            };
            canvas.round(Rect::new(0, 0, view_width(), height), 48.0, card, 255);
            icons::magnifier(&mut canvas, 52, height / 2, theme.muted, card);
            canvas.text(&fonts.regular, "Search settings", 92, 30, 30.0, theme.muted);
        }
        Block::Header(text) => {
            canvas.text(&fonts.semibold, text, 24, 12, 26.0, theme.accent);
        }
        Block::Row { row, first, last } => {
            draw_row(&mut canvas, fonts, colours, row, (*first, *last), pressed);
        }
    }
    canvas
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHITE: u32 = 0xFF_FFFF;

    #[test]
    fn a_row_alone_has_straight_sides() {
        let mut canvas = Canvas::new(200, ROW);
        grouped(&mut canvas, Rect::new(0, 0, 200, ROW), true, true, WHITE);
        for y in 32..ROW - 32 {
            assert_eq!(canvas.colour_at(0, y), WHITE, "row {y}");
        }
    }
}
