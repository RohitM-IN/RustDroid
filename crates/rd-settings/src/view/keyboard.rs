//! The keyboard of the search page.

use super::colours::Colours;
use super::{HEIGHT, KEYBOARD_HEIGHT};
use rd_ui::keyboard;
pub use rd_ui::keyboard::Key;
use rd_ui::{Canvas, Fonts};

/// Where the keyboard begins.
pub const KEYBOARD: u32 = HEIGHT - KEYBOARD_HEIGHT;

pub fn key_at(x: i32, y: i32) -> Option<Key> {
    keyboard::key_at(KEYBOARD, x, y)
}

/// Draws every key.
pub(super) fn draw(canvas: &mut Canvas, fonts: &Fonts, colours: Colours) {
    let card = (colours.card, 255);
    keyboard::draw(canvas, fonts, KEYBOARD, card, colours.theme.text);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_found_under_the_finger() {
        assert_eq!(key_at(39, KEYBOARD as i32 + 40), Some(Key::Letter('q')));
        assert_eq!(key_at(39, KEYBOARD as i32 - 1), None);
    }
}
