//! Text made to fit.

use rd_sdk::Font;

/// As much of `text` as is no wider than `width`.
pub fn fitted(font: &Font, text: &str, size: f32, width: u32) -> String {
    let mut short = text.to_owned();
    while font.width(&short, size) > width && short.pop().is_some() {}
    short
}
