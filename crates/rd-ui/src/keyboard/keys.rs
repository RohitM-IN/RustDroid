//! Where the keys are and what they are.

use crate::Rect;
use crate::screen_size;
use rd_interfaces::device::sized;
use rd_interfaces::window::Keys;

/// From one row of keys to the next: four of them, with a little room round them.
pub(super) fn key_height() -> u32 {
    height().saturating_sub(sized(16)) / 4
}

/// From one letter key to the next.
pub(super) fn pitch() -> u32 {
    sized(70)
}

pub(super) const LETTERS: [&str; 3] = ["qwertyuiop", "asdfghjkl", "zxcvbnm"];

pub(super) const SYMBOLS: [&str; 3] = ["1234567890", "@#$_&-+()/", "*\"':;!?"];

/// The number pad's keys, from the top left.
const PAD: [[Key; 4]; 4] = {
    use Key::{Char, Delete, Enter};
    [
        [Char('1'), Char('2'), Char('3'), Char('-')],
        [Char('4'), Char('5'), Char('6'), Char(',')],
        [Char('7'), Char('8'), Char('9'), Delete],
        [Key::Copy, Char('0'), Char('.'), Enter],
    ]
};

pub(super) const MORE: [&str; 3] = ["~`|^={}[]\\", "<>%€£¥°•§©", "…–—«»×÷"];

/// How much room the keyboard takes.
pub fn height() -> u32 {
    rd_interfaces::window::keyboard_height()
}

/// A key on the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Space,
    Delete,
    Enter,
    /// Capitals among the letters; the other page of symbols among the symbols.
    Shift,
    /// Between letters and symbols.
    Layer,
    Copy,
    Paste,
    Cut,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Shift {
    #[default]
    Off,
    /// For the next letter only.
    Once,
    Locked,
}

/// Which keys are showing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Look {
    pub(super) kind: Keys,
    pub(super) symbols: bool,
    /// Among the symbols, only ever off or once: which page.
    pub(super) shift: Shift,
}

/// Where each key is and what it is, for a keyboard whose top is at `top`.
pub fn keys(top: u32, look: Look) -> impl Iterator<Item = (Rect, Key)> {
    let number = look.kind == Keys::Number;
    let letters = (!number).then(|| letter_keys(top, look));
    let pad = number.then(|| pad_keys(top));
    letters
        .into_iter()
        .flatten()
        .chain(pad.into_iter().flatten())
}

fn pad_keys(top: u32) -> impl Iterator<Item = (Rect, Key)> {
    let edge = screen_size().0.saturating_sub(sized(720)) / 2;
    (0..).zip(PAD).flat_map(move |(line, row)| {
        (0..).zip(row).map(move |(at, key)| {
            let area = Rect::new(
                edge + at * sized(180) + sized(4),
                top + sized(8) + line * key_height() + sized(4),
                sized(172),
                key_height() - sized(8),
            );
            (area, key)
        })
    })
}

fn letter_keys(top: u32, look: Look) -> impl Iterator<Item = (Rect, Key)> {
    let row = move |at: u32| top + sized(8) + at * key_height() + sized(4);
    let rows = match (look.symbols, look.shift) {
        (false, _) => LETTERS,
        (true, Shift::Off) => SYMBOLS,
        (true, _) => MORE,
    };
    let capitals = !look.symbols && look.shift != Shift::Off;
    let characters = (0..).zip(rows).flat_map(move |(line, characters)| {
        let across = characters.chars().count() as u32 * pitch();
        let left = screen_size().0.saturating_sub(across) / 2;
        (0..).zip(characters.chars()).map(move |(at, c)| {
            let area = Rect::new(
                left + at * pitch() + sized(4),
                row(line),
                pitch() - sized(8),
                key_height() - sized(8),
            );
            let c = if capitals { c.to_ascii_uppercase() } else { c };
            (area, Key::Char(c))
        })
    });
    // The wide keys' places are those of a 720 pixel row, which is kept in the middle.
    let edge = screen_size().0.saturating_sub(sized(720)) / 2;
    let wide = move |x, line, width, key| {
        let height = key_height() - sized(8);
        let area = Rect::new(edge + sized(x), row(line), sized(width), height);
        (area, key)
    };
    characters
        .chain([
            wide(8, 2, 96, Key::Shift),
            wide(616, 2, 96, Key::Delete),
            wide(8, 3, 120, Key::Layer),
            // Among the symbols the clipboard's keys take the place of the punctuation.
            wide(
                136,
                3,
                70,
                if look.symbols {
                    Key::Copy
                } else {
                    Key::Char(if look.kind == Keys::Email { '@' } else { ',' })
                },
            ),
            // Among the symbols space gives up some of its room to the clipboard's third key.
            if look.symbols {
                wide(214, 3, 70, Key::Cut)
            } else {
                wide(214, 3, 292, Key::Space)
            },
            wide(
                514,
                3,
                70,
                if look.symbols {
                    Key::Paste
                } else {
                    Key::Char('.')
                },
            ),
            wide(592, 3, 120, Key::Enter),
        ])
        .chain(look.symbols.then(|| wide(292, 3, 214, Key::Space)))
}

/// The key under a finger. The gaps between keys belong to the keys beside them.
pub(super) fn key_at(top: u32, look: Look, x: i32, y: i32) -> Option<(Rect, Key)> {
    keys(top, look).find(|(area, _)| {
        let gap = sized(4);
        let (left, up) = (area.x.saturating_sub(gap), area.y.saturating_sub(gap));
        Rect::new(left, up, area.width + 2 * gap, area.height + 2 * gap).contains(x, y)
    })
}
