//! The on-screen keyboard: where its keys are, how they look and what a finger on them types.
//!
//! A key types as soon as it is touched. The program passes on presses and releases, and while
//! [`Keyboard::repeating`] is true also calls [`Keyboard::repeat`] as time goes by.

mod keys;
mod paint;
#[cfg(test)]
mod tests;

pub use keys::{Key, Look, height, keys};
pub use paint::draw;
pub use rd_interfaces::window::{Keys, Typed};

use self::keys::Shift;
use self::keys::key_at;
use self::paint::label;
use self::paint::write;
use crate::Canvas;
use crate::Fonts;
use crate::Rect;
use crate::screen_size;
use crate::theme::Theme;
use rd_interfaces::device::sized;
use rd_interfaces::device::sizedf;
use std::time::Duration;
use std::time::Instant;

/// Shift twice within this long locks capitals.
const DOUBLE: Duration = Duration::from_millis(400);

/// How long delete is held before it repeats, and then how often it does.
const HELD: Duration = Duration::from_millis(450);

const AGAIN: Duration = Duration::from_millis(60);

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

impl Keyboard {
    /// A keyboard showing the keys for `kind`.
    pub fn for_keys(kind: Keys) -> Self {
        let mut keyboard = Self::default();
        keyboard.look.kind = kind;
        keyboard
    }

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
            Key::Cut => Some(Typed::Cut),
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
                    kind: self.look.kind,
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
