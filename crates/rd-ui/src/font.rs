//! Fonts, and text measured with them.

use super::canvas::Canvas;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::PoisonError;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Mutex, MutexGuard};

/// Where the image keeps the system's fonts.
const FOLDER: &str = "/usr/share/rustdroid/fonts";

/// The typefaces the system can be written in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Typeface {
    #[default]
    Inter,
    Lato,
    Comfortaa,
    Quicksand,
    Plex,
}

impl Typeface {
    pub const ALL: &[Self] = &[
        Self::Inter,
        Self::Lato,
        Self::Comfortaa,
        Self::Quicksand,
        Self::Plex,
    ];

    /// As the setting holds it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Inter => "inter",
            Self::Lato => "lato",
            Self::Comfortaa => "comfortaa",
            Self::Quicksand => "quicksand",
            Self::Plex => "plex",
        }
    }

    /// As the user sees it.
    pub fn title(self) -> &'static str {
        match self {
            Self::Inter => "Inter",
            Self::Lato => "Lato",
            Self::Comfortaa => "Comfortaa",
            Self::Quicksand => "Quicksand",
            Self::Plex => "Plex Serif",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|face| face.name() == name)
    }

    /// The file of one of its two weights.
    fn path(self, strong: bool) -> String {
        let weight = if strong { "semibold" } else { "regular" };
        format!("{FOLDER}/{}-{weight}", self.name())
    }
}

/// The typeface of the theme in force.
static CHOSEN: AtomicU8 = AtomicU8::new(0);

/// Has the system's fonts be `face` from now on, those already loaded included.
pub(crate) fn follow(face: Typeface) {
    CHOSEN.store(face as u8, Ordering::Relaxed);
}

fn chosen() -> Typeface {
    let at = usize::from(CHOSEN.load(Ordering::Relaxed));
    Typeface::ALL.get(at).copied().unwrap_or_default()
}

/// A letter as drawn at one size.
pub(super) type Glyph = Arc<(fontdue::Metrics, Vec<u8>)>;

/// Letters kept drawn, after which they are started again: a few screens' worth in every size.
pub(super) const GLYPHS: usize = 2048;

struct Face {
    font: fontdue::Font,
    of: Typeface,
    /// Drawing a letter costs far more than copying it, and screens repeat them.
    glyphs: HashMap<(char, u32), Glyph>,
}

pub struct Font {
    face: Mutex<Face>,
    /// For a font that is whatever the theme says, whether it is the heavier weight.
    follows: Option<bool>,
}

fn read(path: &str) -> std::io::Result<fontdue::Font> {
    let bytes = std::fs::read(path)?;
    fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default())
        .map_err(std::io::Error::other)
}

impl Font {
    /// The font in a file.
    pub fn load(path: &str) -> std::io::Result<Self> {
        Self::new(path, Typeface::default(), None)
    }

    fn new(path: &str, of: Typeface, follows: Option<bool>) -> std::io::Result<Self> {
        let face = Face {
            font: read(path)?,
            of,
            glyphs: HashMap::new(),
        };
        Ok(Self {
            face: Mutex::new(face),
            follows,
        })
    }

    fn face(&self) -> MutexGuard<'_, Face> {
        let mut face = self.face.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(strong) = self.follows {
            let now = chosen();
            if face.of != now {
                // One that cannot be read leaves the one there was.
                if let Ok(font) = read(&now.path(strong)) {
                    face.font = font;
                    face.glyphs.clear();
                }
                face.of = now;
            }
        }
        face
    }

    /// How far a line of text advances.
    pub fn width(&self, text: &str, size: f32) -> u32 {
        let face = self.face();
        let advance = |c| face.font.metrics(c, size).advance_width;
        text.chars().map(advance).sum::<f32>().ceil() as u32
    }

    /// How far below the top of a line the letters stand.
    pub(crate) fn ascent(&self, size: f32) -> f32 {
        let metrics = self.face().font.horizontal_line_metrics(size);
        metrics.map_or(size, |m| m.ascent)
    }

    pub(crate) fn glyph(&self, character: char, size: f32) -> Glyph {
        let mut face = self.face();
        let Face { font, glyphs, .. } = &mut *face;
        if glyphs.len() >= GLYPHS {
            glyphs.clear();
        }
        let drawn = glyphs
            .entry((character, size.to_bits()))
            .or_insert_with(|| Arc::new(font.rasterize(character, size)));
        Arc::clone(drawn)
    }
}

/// The two weights every system screen uses.
pub struct Fonts {
    pub regular: Font,
    pub semibold: Font,
}

impl Fonts {
    /// The system's fonts, which change as the theme does.
    pub fn load() -> std::io::Result<Self> {
        let face = chosen();
        let font = |strong| Font::new(&face.path(strong), face, Some(strong));
        Ok(Self {
            regular: font(false)?,
            semibold: font(true)?,
        })
    }

    /// One typeface whatever the theme, to show what it looks like.
    pub fn of(face: Typeface) -> std::io::Result<Self> {
        let font = |strong| Font::new(&face.path(strong), face, None);
        Ok(Self {
            regular: font(false)?,
            semibold: font(true)?,
        })
    }
}

/// Text centred on `x`.
pub fn centred(canvas: &mut Canvas, font: &Font, text: &str, x: u32, y: u32, size: f32, rgb: u32) {
    let left = x.saturating_sub(font.width(text, size) / 2);
    canvas.text(font, text, left, y, size, rgb);
}
