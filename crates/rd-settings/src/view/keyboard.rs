//! The keyboard of the search page.

use super::{HEIGHT, KEYBOARD_HEIGHT};
pub use rd_ui::keyboard::{Keyboard, Typed};

/// Where the keyboard begins.
pub const KEYBOARD: u32 = HEIGHT - KEYBOARD_HEIGHT;

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn keys_are_found_under_the_finger() {
        let mut keyboard = Keyboard::default();
        let typed = keyboard.press(KEYBOARD, 39, KEYBOARD as i32 + 40, Instant::now());
        assert_eq!(typed, Some(Typed::Char('q')));
    }
}
