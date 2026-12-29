//! Fonts, and text measured with them.

use super::canvas::Canvas;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::PoisonError;

pub const REGULAR: &str = "/usr/share/rustdroid/font-regular.otf";

pub const SEMIBOLD: &str = "/usr/share/rustdroid/font-semibold.otf";

/// A letter as drawn at one size.
pub(super) type Glyph = Arc<(fontdue::Metrics, Vec<u8>)>;

/// Letters kept drawn, after which they are started again: a few screens' worth in every size.
pub(super) const GLYPHS: usize = 2048;

pub struct Font {
    pub(crate) font: fontdue::Font,
    /// Drawing a letter costs far more than copying it, and screens repeat them.
    glyphs: Mutex<HashMap<(char, u32), Glyph>>,
}

impl Font {
    pub fn load(path: &str) -> std::io::Result<Self> {
        let bytes = std::fs::read(path)?;
        fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default())
            .map(|font| Self {
                font,
                glyphs: Mutex::default(),
            })
            .map_err(std::io::Error::other)
    }

    /// How far a line of text advances.
    pub fn width(&self, text: &str, size: f32) -> u32 {
        let advance = |c| self.font.metrics(c, size).advance_width;
        text.chars().map(advance).sum::<f32>().ceil() as u32
    }

    pub(crate) fn glyph(&self, character: char, size: f32) -> Glyph {
        let mut glyphs = self.glyphs.lock().unwrap_or_else(PoisonError::into_inner);
        if glyphs.len() >= GLYPHS {
            glyphs.clear();
        }
        let drawn = glyphs
            .entry((character, size.to_bits()))
            .or_insert_with(|| Arc::new(self.font.rasterize(character, size)));
        Arc::clone(drawn)
    }
}

/// The two weights every system screen uses.
pub struct Fonts {
    pub regular: Font,
    pub semibold: Font,
}

impl Fonts {
    pub fn load() -> std::io::Result<Self> {
        Ok(Self {
            regular: Font::load(REGULAR)?,
            semibold: Font::load(SEMIBOLD)?,
        })
    }
}

/// Text centred on `x`.
pub fn centred(canvas: &mut Canvas, font: &Font, text: &str, x: u32, y: u32, size: f32, rgb: u32) {
    let left = x.saturating_sub(font.width(text, size) / 2);
    canvas.text(font, text, left, y, size, rgb);
}
