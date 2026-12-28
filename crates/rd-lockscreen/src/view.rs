//! What the lock screen looks like.

use rd_ui::theme::Theme;
use rd_ui::{Canvas, Fonts, SCREEN, centred};

pub fn lock(canvas: &mut Canvas, fonts: &Fonts, theme: &Theme, (time, date): (&str, &str)) {
    canvas.gradient(theme.top, theme.bottom);
    let middle = SCREEN.0 / 2;
    let mut line = |font, text: &str, y, size, colour| {
        centred(canvas, font, text, middle, y, size, colour);
    };
    line(&fonts.semibold, time, 260, 144.0, theme.text);
    line(&fonts.regular, date, 440, 32.0, theme.muted);
    let hint = "Swipe up to unlock";
    line(&fonts.regular, hint, SCREEN.1 - 120, 26.0, theme.muted);
}
