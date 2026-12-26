//! The keyboard of the search page.

use super::colours::Colours;
use super::{HEIGHT, KEYBOARD_HEIGHT};
use rd_ui::SCREEN;
use rd_ui::{Canvas, Fonts, Rect};

/// Where the keyboard begins.
pub const KEYBOARD: u32 = HEIGHT - KEYBOARD_HEIGHT;
const KEY_HEIGHT: u32 = 96;
const KEY_ROWS: [&str; 3] = ["qwertyuiop", "asdfghjkl", "zxcvbnm"];

/// What a key of the on-screen keyboard does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Letter(char),
    Space,
    Delete,
}

pub(super) fn keys() -> impl Iterator<Item = (Rect, Key)> {
    let row = |at: u32| KEYBOARD + 8 + at * KEY_HEIGHT;
    let letters = (0..).zip(KEY_ROWS).flat_map(move |(line, letters)| {
        let left = (SCREEN.0 - letters.len() as u32 * 70) / 2;
        // The last row leaves room for the delete key.
        let left = if line == 2 { left - 45 } else { left };
        (0..).zip(letters.chars()).map(move |(at, letter)| {
            let area = Rect::new(left + at * 70 + 4, row(line) + 4, 62, KEY_HEIGHT - 8);
            (area, Key::Letter(letter))
        })
    });
    let delete = (Rect::new(564, row(2) + 4, 132, KEY_HEIGHT - 8), Key::Delete);
    let space = (Rect::new(180, row(3) + 4, 360, KEY_HEIGHT - 8), Key::Space);
    letters.chain([delete, space])
}

pub fn key_at(x: i32, y: i32) -> Option<Key> {
    keys()
        .find(|(area, _)| area.contains(x, y))
        .map(|(_, key)| key)
}

/// Draws every key.
pub(super) fn draw(canvas: &mut Canvas, fonts: &Fonts, colours: Colours) {
    let theme = colours.theme;
    for (area, key) in keys() {
        canvas.round(area, 16.0, colours.card, 255);
        let label = match key {
            Key::Letter(letter) => letter.to_string(),
            Key::Space => "space".into(),
            Key::Delete => "delete".into(),
        };
        let size = if label.len() == 1 { 34.0 } else { 26.0 };
        let x = area.x + area.width.saturating_sub(fonts.regular.width(&label, size)) / 2;
        canvas.text(&fonts.regular, &label, x, area.y + 24, size, theme.text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_found_by_position() {
        assert_eq!(key_at(39, KEYBOARD as i32 + 40), Some(Key::Letter('q')));
        assert_eq!(key_at(39, KEYBOARD as i32 - 1), None);
    }
}
