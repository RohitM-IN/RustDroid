//! What a control is painted on and with.

use crate::Canvas;
use crate::Font;
use crate::Fonts;
use crate::theme::Theme;

/// What a control is painted on and with.
pub struct Brush<'a> {
    pub canvas: &'a mut Canvas,
    pub fonts: &'a Fonts,
    pub theme: Theme,
}

/// `text` shortened with an ellipsis to fit `width`.
pub(super) fn cut(font: &Font, text: &str, size: f32, width: u32) -> String {
    if font.width(text, size) <= width {
        return text.into();
    }
    let mut cut = text.to_owned();
    while cut.pop().is_some() && font.width(&format!("{cut}…"), size) > width {}
    format!("{cut}…")
}
