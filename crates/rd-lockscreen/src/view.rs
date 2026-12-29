//! What the lock screen looks like.

use rd_interfaces::device::{sized, sizedf};
use rd_interfaces::notifications::Notification;
use rd_ui::theme::Theme;
use rd_ui::{Canvas, Fonts, Rect, centred, notices, screen_size};

/// How many notifications there is room for.
const CARDS: usize = 3;

pub fn lock(
    canvas: &mut Canvas,
    fonts: &Fonts,
    theme: &Theme,
    (time, date): (&str, &str),
    shown: &[Notification],
) {
    canvas.gradient(theme.top, theme.bottom);
    for (at, notice) in shown.iter().take(CARDS).enumerate() {
        let top = sized(560) + at as u32 * notices::card_step();
        let width = screen_size().0.saturating_sub(sized(72));
        let area = Rect::new(sized(36), top, width, notices::card_height());
        notices::card(canvas, fonts, theme, area, 0, notice);
    }
    let middle = screen_size().0 / 2;
    let mut line = |font, text: &str, y, size, colour| {
        centred(canvas, font, text, middle, y, sizedf(size), colour);
    };
    line(&fonts.semibold, time, sized(260), 144.0, theme.text);
    line(&fonts.regular, date, sized(440), 32.0, theme.muted);
    let hint = "Swipe up to unlock";
    line(
        &fonts.regular,
        hint,
        screen_size().1.saturating_sub(sized(120)),
        26.0,
        theme.muted,
    );
}
