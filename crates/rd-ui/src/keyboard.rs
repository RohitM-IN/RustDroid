//! The on-screen keyboard, for searching.

use crate::{Canvas, Fonts, Rect, SCREEN};

const KEY_HEIGHT: u32 = 96;
const ROWS: [&str; 3] = ["qwertyuiop", "asdfghjkl", "zxcvbnm"];
/// How much room the keyboard takes.
pub const HEIGHT: u32 = 4 * KEY_HEIGHT + 16;

/// What a key does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Letter(char),
    Space,
    Delete,
}

/// Where each key is, for a keyboard whose top is at `top`.
pub fn keys(top: u32) -> impl Iterator<Item = (Rect, Key)> {
    let row = move |at: u32| top + 8 + at * KEY_HEIGHT;
    let letters = (0..).zip(ROWS).flat_map(move |(line, letters)| {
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

pub fn key_at(top: u32, x: i32, y: i32) -> Option<Key> {
    keys(top)
        .find(|(area, _)| area.contains(x, y))
        .map(|(_, key)| key)
}

/// Draws every key, `key` on `card` colour.
pub fn draw(canvas: &mut Canvas, fonts: &Fonts, top: u32, card: (u32, u8), text: u32) {
    for (area, key) in keys(top) {
        canvas.round(area, 16.0, card.0, card.1);
        let label = match key {
            Key::Letter(letter) => letter.to_string(),
            Key::Space => "space".into(),
            Key::Delete => "delete".into(),
        };
        let size = if label.len() == 1 { 34.0 } else { 26.0 };
        let x = area.x + area.width.saturating_sub(fonts.regular.width(&label, size)) / 2;
        canvas.text(&fonts.regular, &label, x, area.y + 24, size, text);
    }
}
