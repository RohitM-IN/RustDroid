//! The on-screen keyboard: where its keys are, how they look and what a finger on them types.
//!
//! A key types as soon as it is touched. The program passes on presses and releases, and while
//! [`Keyboard::repeating`] is true also calls [`Keyboard::repeat`] as time goes by.

use crate::theme::Theme;
use crate::{Canvas, Fonts, Rect, screen_size};
use rd_interfaces::device::{sized, sizedf};
use std::time::{Duration, Instant};

/// From one row of keys to the next: four of them, with a little room round them.
fn key_height() -> u32 {
    height().saturating_sub(sized(16)) / 4
}
/// From one letter key to the next.
fn pitch() -> u32 {
    sized(70)
}
const LETTERS: [&str; 3] = ["qwertyuiop", "asdfghjkl", "zxcvbnm"];
const SYMBOLS: [&str; 3] = ["1234567890", "@#$_&-+()/", "*\"':;!?"];
const MORE: [&str; 3] = ["~`|^={}[]\\", "<>%€£¥°•§©", "…–—«»×÷"];
/// Shift twice within this long locks capitals.
const DOUBLE: Duration = Duration::from_millis(400);
/// How long delete is held before it repeats, and then how often it does.
const HELD: Duration = Duration::from_millis(450);
const AGAIN: Duration = Duration::from_millis(60);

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
}

pub use rd_interfaces::window::Typed;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Shift {
    #[default]
    Off,
    /// For the next letter only.
    Once,
    Locked,
}

/// Which keys are showing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Look {
    symbols: bool,
    /// Among the symbols, only ever off or once: which page.
    shift: Shift,
}

/// A finger on the keyboard.
struct Touch {
    /// The key it landed on, if not between keys, and where that is.
    key: Option<(Rect, Key)>,
    /// When the key types again.
    again: Option<Instant>,
}

#[derive(Default)]
pub struct Keyboard {
    look: Look,
    /// When shift was last touched.
    shifted: Option<Instant>,
    touch: Option<Touch>,
}

/// What pasting `text` types. Where only one line can be, `lines` is false.
pub fn pasted(text: &str, lines: bool) -> impl Iterator<Item = Typed> {
    text.chars().filter_map(move |c| match c {
        '\n' if lines => Some(Typed::Enter),
        '\n' => Some(Typed::Char(' ')),
        c if c.is_control() => None,
        c => Some(Typed::Char(c)),
    })
}

/// Where each key is and what it is, for a keyboard whose top is at `top`.
pub fn keys(top: u32, look: Look) -> impl Iterator<Item = (Rect, Key)> {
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
    characters.chain([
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
                Key::Char(',')
            },
        ),
        wide(214, 3, 292, Key::Space),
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
}

/// The key under a finger. The gaps between keys belong to the keys beside them.
fn key_at(top: u32, look: Look, x: i32, y: i32) -> Option<(Rect, Key)> {
    keys(top, look).find(|(area, _)| {
        let gap = sized(4);
        let (left, up) = (area.x.saturating_sub(gap), area.y.saturating_sub(gap));
        Rect::new(left, up, area.width + 2 * gap, area.height + 2 * gap).contains(x, y)
    })
}

fn label(look: Look, key: Key) -> String {
    match key {
        Key::Char(c) => c.to_string(),
        Key::Space => "space".into(),
        Key::Delete => "delete".into(),
        Key::Enter => "enter".into(),
        Key::Copy => "copy".into(),
        Key::Paste => "paste".into(),
        Key::Shift => match (look.symbols, look.shift) {
            (false, Shift::Locked) => "caps",
            (false, _) => "shift",
            (true, Shift::Off) => "=\\<",
            (true, _) => "?123",
        }
        .into(),
        Key::Layer => if look.symbols { "ABC" } else { "?123" }.into(),
    }
}

/// Draws a key's label in the middle of it.
fn write(canvas: &mut Canvas, fonts: &Fonts, area: Rect, label: &str, colour: u32) {
    let size = if label.chars().count() == 1 {
        sizedf(34.0)
    } else {
        sizedf(26.0)
    };
    let x = area.x + area.width.saturating_sub(fonts.regular.width(label, size)) / 2;
    canvas.text(&fonts.regular, label, x, area.y + sized(24), size, colour);
}

/// Draws every key, `key` on `card` colour. Keys that are on are in the accent colour.
pub fn draw(
    canvas: &mut Canvas,
    fonts: &Fonts,
    top: u32,
    look: Look,
    card: (u32, u8),
    theme: Theme,
) {
    for (area, key) in keys(top, look) {
        let on =
            key == Key::Enter || (key == Key::Shift && !look.symbols && look.shift != Shift::Off);
        let (fill, colour) = if on {
            ((theme.accent, 255), theme.on_accent)
        } else {
            (card, theme.text)
        };
        canvas.round(area, sizedf(16.0), fill.0, fill.1);
        write(canvas, fonts, area, &label(look, key), colour);
    }
}

impl Keyboard {
    pub fn look(&self) -> Look {
        self.look
    }

    /// Whether a finger is on the keyboard, so that what it does next is not for anything else.
    pub fn touched(&self) -> bool {
        self.touch.is_some()
    }

    pub fn repeating(&self) -> bool {
        self.touch.as_ref().is_some_and(|t| t.again.is_some())
    }

    /// A finger landed at `x`, `y`, which is on a keyboard whose top is at `top`.
    pub fn press(&mut self, top: u32, x: i32, y: i32, now: Instant) -> Option<Typed> {
        let key = key_at(top, self.look, x, y);
        let again = matches!(key, Some((_, Key::Delete))).then(|| now + HELD);
        self.touch = Some(Touch { key, again });
        match key?.1 {
            Key::Char(c) => {
                // A capital asked for once is used up by the letter.
                if !self.look.symbols && self.look.shift == Shift::Once && c.is_alphabetic() {
                    self.look.shift = Shift::Off;
                }
                Some(Typed::Char(c))
            }
            Key::Space => Some(Typed::Char(' ')),
            Key::Delete => Some(Typed::Delete),
            Key::Enter => Some(Typed::Enter),
            Key::Copy => Some(Typed::Copy),
            Key::Paste => Some(Typed::Paste),
            Key::Shift => {
                let twice = self.shifted.is_some_and(|at| now - at < DOUBLE);
                self.look.shift = match self.look.shift {
                    Shift::Off => Shift::Once,
                    Shift::Once if twice && !self.look.symbols => Shift::Locked,
                    _ => Shift::Off,
                };
                self.shifted = Some(now);
                None
            }
            Key::Layer => {
                self.look = Look {
                    symbols: !self.look.symbols,
                    shift: Shift::Off,
                };
                self.shifted = None;
                None
            }
        }
    }

    /// The finger lifted.
    pub fn release(&mut self) {
        self.touch = None;
    }

    /// What a key held long enough types again.
    pub fn repeat(&mut self, now: Instant) -> Option<Typed> {
        let again = self.touch.as_mut()?.again.as_mut()?;
        if now < *again {
            return None;
        }
        *again = now + AGAIN;
        Some(Typed::Delete)
    }

    /// Where the key under the finger is also shown, above it, if it types a character.
    pub fn bubble(&self) -> Option<Rect> {
        let (area, key) = self.touch.as_ref().and_then(|t| t.key)?;
        let width = area.width + sized(24);
        let x = (area.x.saturating_sub(sized(12))).min(screen_size().0 - width);
        matches!(key, Key::Char(_))
            .then(|| Rect::new(x, area.y.saturating_sub(sized(108)), width, sized(100)))
    }

    /// Draws the key under the finger lit up, over the keyboard. A character is also shown above
    /// it, where the finger does not hide it.
    pub fn draw_touched(&self, canvas: &mut Canvas, fonts: &Fonts, theme: Theme) {
        let Some((area, key)) = self.touch.as_ref().and_then(|t| t.key) else {
            return;
        };
        canvas.round(area, sizedf(16.0), theme.accent, 255);
        // From the look as it is now, as shift's label changes when it is touched.
        let text = label(self.look, key);
        write(canvas, fonts, area, &text, theme.on_accent);
        if let Some((Key::Char(c), bubble)) = self.bubble().map(|bubble| (key, bubble)) {
            let (x, width) = (bubble.x, bubble.width);
            canvas.round(bubble, sizedf(24.0), theme.accent, 255);
            let text = c.to_string();
            let left = x + width.saturating_sub(fonts.semibold.width(&text, sizedf(52.0))) / 2;
            canvas.text(
                &fonts.semibold,
                &text,
                left,
                bubble.y + sized(18),
                sizedf(52.0),
                theme.on_accent,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOP: u32 = 1000;

    fn tap(keyboard: &mut Keyboard, key: Key, now: Instant) -> Option<Typed> {
        let (area, _) = keys(TOP, keyboard.look())
            .find(|&(_, k)| k == key)
            .expect("the key is showing");
        let typed = keyboard.press(TOP, area.x as i32 + 1, area.y as i32 + 1, now);
        keyboard.release();
        typed
    }

    #[test]
    fn shift_is_for_one_letter_and_twice_locks() {
        let (mut keyboard, now) = (Keyboard::default(), Instant::now());
        tap(&mut keyboard, Key::Shift, now);
        assert_eq!(
            tap(&mut keyboard, Key::Char('A'), now),
            Some(Typed::Char('A'))
        );
        assert_eq!(
            tap(&mut keyboard, Key::Char('a'), now),
            Some(Typed::Char('a'))
        );

        let later = now + 2 * DOUBLE;
        tap(&mut keyboard, Key::Shift, later);
        tap(&mut keyboard, Key::Shift, later);
        tap(&mut keyboard, Key::Char('A'), later);
        assert_eq!(
            tap(&mut keyboard, Key::Char('B'), later),
            Some(Typed::Char('B'))
        );
        tap(&mut keyboard, Key::Shift, later);
        assert_eq!(
            tap(&mut keyboard, Key::Char('b'), later),
            Some(Typed::Char('b'))
        );
    }

    #[test]
    fn symbols_have_two_pages() {
        let (mut keyboard, now) = (Keyboard::default(), Instant::now());
        tap(&mut keyboard, Key::Layer, now);
        assert_eq!(
            tap(&mut keyboard, Key::Char('7'), now),
            Some(Typed::Char('7'))
        );
        tap(&mut keyboard, Key::Shift, now);
        assert_eq!(
            tap(&mut keyboard, Key::Char('{'), now),
            Some(Typed::Char('{'))
        );
        tap(&mut keyboard, Key::Layer, now);
        assert_eq!(
            tap(&mut keyboard, Key::Char('q'), now),
            Some(Typed::Char('q'))
        );
    }

    #[test]
    fn delete_repeats_while_held() {
        let (mut keyboard, now) = (Keyboard::default(), Instant::now());
        let typed = keyboard.press(TOP, 650, TOP as i32 + 250, now);
        assert_eq!(typed, Some(Typed::Delete));
        assert_eq!(keyboard.repeat(now + HELD / 2), None);
        assert_eq!(keyboard.repeat(now + HELD), Some(Typed::Delete));
        assert_eq!(keyboard.repeat(now + HELD), None);
        assert_eq!(keyboard.repeat(now + HELD + AGAIN), Some(Typed::Delete));
        keyboard.release();
        assert!(!keyboard.repeating());
    }

    #[test]
    fn every_key_is_on_the_screen_and_apart_from_the_others() {
        for symbols in [false, true] {
            for shift in [Shift::Off, Shift::Once] {
                let all: Vec<_> = keys(TOP, Look { symbols, shift }).collect();
                for (at, (a, key)) in all.iter().enumerate() {
                    assert!(a.x + a.width <= screen_size().0, "{key:?}");
                    assert!(a.y + a.height <= TOP + height(), "{key:?}");
                    for (b, other) in &all[at + 1..] {
                        let apart = a.x + a.width <= b.x
                            || b.x + b.width <= a.x
                            || a.y + a.height <= b.y
                            || b.y + b.height <= a.y;
                        assert!(apart, "{key:?} and {other:?}");
                    }
                }
            }
        }
    }
}
