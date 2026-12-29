//! What the lock screen looks like.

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
        let area = Rect::new(36, 560 + at as u32 * notices::STEP, 648, notices::CARD);
        notices::card(canvas, fonts, theme, area, 0, notice);
    }
    let middle = screen_size().0 / 2;
    let mut line = |font, text: &str, y, size, colour| {
        centred(canvas, font, text, middle, y, size, colour);
    };
    line(&fonts.semibold, time, 260, 144.0, theme.text);
    line(&fonts.regular, date, 440, 32.0, theme.muted);
    let hint = "Swipe up to unlock";
    line(
        &fonts.regular,
        hint,
        screen_size().1 - 120,
        26.0,
        theme.muted,
    );
}
