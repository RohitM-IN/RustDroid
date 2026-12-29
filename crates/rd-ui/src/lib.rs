//! Drawing for system applications: shapes, text, colours and hit testing.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

pub mod icons;
pub mod keyboard;
pub mod notices;
mod paint;
pub mod scroll;
pub mod sheet;
pub mod skin;
mod sprite;
pub use paint::Ink;
pub use sprite::Sprite;
pub mod theme;
pub mod time;

/// Runs a program's time on screen for ever. A session ends when the compositor or another
/// service it needs goes away; the next one opens a new window. `tag` names the program in logs.
pub fn keep_running<E: std::fmt::Display>(
    tag: &str,
    mut session: impl FnMut() -> Result<std::convert::Infallible, E>,
) -> ! {
    // Soon at first, as at boot what is missing is about to appear; then once a second.
    const SOONEST: std::time::Duration = std::time::Duration::from_millis(50);
    const LATEST: std::time::Duration = std::time::Duration::from_secs(1);
    let mut wait = SOONEST;
    loop {
        let began = std::time::Instant::now();
        let Err(error) = session();
        if began.elapsed() > LATEST {
            wait = SOONEST;
        }
        if wait == LATEST {
            println!("[{tag}] waiting: {error}");
        }
        std::thread::sleep(wait);
        wait = (wait * 2).min(LATEST);
    }
}
#[cfg(target_os = "linux")]
mod window;

#[cfg(target_os = "linux")]
pub use window::Window;

pub const REGULAR: &str = "/usr/share/rustdroid/font-regular.otf";
pub const SEMIBOLD: &str = "/usr/share/rustdroid/font-semibold.otf";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl Rect {
    pub const fn new(x: u32, y: u32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Whether a position relative to the surface is inside. Positions may be negative.
    pub fn contains(&self, x: i32, y: i32) -> bool {
        let inside = |v: i32, start: u32, length: u32| {
            u32::try_from(v).is_ok_and(|v| v >= start && v - start < length)
        };
        inside(x, self.x, self.width) && inside(y, self.y, self.height)
    }
}

/// A letter as drawn at one size.
type Glyph = Arc<(fontdue::Metrics, Vec<u8>)>;

/// Letters kept drawn, after which they are started again: a few screens' worth in every size.
const GLYPHS: usize = 2048;

pub struct Font {
    font: fontdue::Font,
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

    fn glyph(&self, character: char, size: f32) -> Glyph {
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

/// Unchanged rows that two changed areas may have between them and still be taken as one.
const NEAR: u32 = 48;

/// The areas in which two pictures of a `size` differ: one for each run of changed rows.
/// All of it, if there was no picture before.
pub fn changes(before: &[u8], after: &[u8], size: (u32, u32)) -> Vec<Rect> {
    if before.len() != after.len() {
        return vec![Rect::new(0, 0, size.0, size.1)];
    }
    let row = size.0 as usize * 4;
    let mut areas: Vec<Rect> = Vec::new();
    for (y, (old, new)) in (0..).zip(before.chunks_exact(row).zip(after.chunks_exact(row))) {
        if old == new {
            continue;
        }
        let differs = |(a, b): (&[u8], &[u8])| a != b;
        let pairs = || old.chunks_exact(4).zip(new.chunks_exact(4));
        let left = pairs().position(differs).unwrap_or(0) as u32;
        let right = size.0 - pairs().rev().position(differs).unwrap_or(0) as u32;
        match areas.last_mut() {
            // Areas close together are sent as one: each one sent costs a picture of its own,
            // which is far more than a few unchanged rows.
            Some(last) if y - (last.y + last.height) <= NEAR => {
                let start = last.x.min(left);
                last.width = (last.x + last.width).max(right) - start;
                last.x = start;
                last.height = y - last.y + 1;
            }
            _ => areas.push(Rect::new(left, y, right - left, 1)),
        }
    }
    areas
}

/// XRGB8888 pixels, little-endian.
#[derive(Clone)]
pub struct Canvas {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

/// `colour` over `under`, with `coverage` out of 255.
fn blend(under: u8, colour: u8, coverage: u8) -> u8 {
    let (under, colour, coverage) = (u32::from(under), u32::from(colour), u32::from(coverage));
    ((colour * coverage + under * (255 - coverage) + 127) / 255) as u8
}

impl Canvas {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            pixels: vec![0; width as usize * height as usize * 4],
        }
    }

    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    fn paint(&mut self, x: i64, y: i64, rgb: u32, coverage: u8) {
        // Most of a letter's box is empty.
        if coverage == 0
            || x < 0
            || y < 0
            || x >= i64::from(self.width)
            || y >= i64::from(self.height)
        {
            return;
        }
        let at = (y as usize * self.width as usize + x as usize) * 4;
        for (target, colour) in self.pixels[at..at + 3].iter_mut().zip(rgb.to_le_bytes()) {
            *target = blend(*target, colour, coverage);
        }
    }

    /// The picture at another size, each pixel the mean of four from where it came.
    pub fn shrunk(&self, width: u32, height: u32) -> Canvas {
        let mut small = Canvas::new(width, height);
        let from = |at: u32, size: u32, full: u32| {
            [1, 3].map(|quarter| ((at * 4 + quarter) * full / (size * 4)) as usize)
        };
        for y in 0..height {
            let rows = from(y, height, self.height);
            for x in 0..width {
                let columns = from(x, width, self.width);
                let target = (y * width + x) as usize * 4;
                for channel in 0..4 {
                    let sum: u32 = rows
                        .iter()
                        .flat_map(|row| columns.map(|column| row * self.width as usize + column))
                        .map(|at| u32::from(self.pixels[at * 4 + channel]))
                        .sum();
                    small.pixels[target + channel] = (sum / 4) as u8;
                }
            }
        }
        small
    }

    /// Copies another canvas so that its top left corner is at `x`, `y`, keeping to the rows
    /// from `top` up to `bottom`. `y` may be above the canvas.
    pub fn blit(&mut self, from: &Canvas, x: u32, y: i32, top: u32, bottom: u32) {
        let width = from.width.min(self.width.saturating_sub(x)) as usize * 4;
        let first = i64::from(top).max(i64::from(y));
        let last = i64::from(bottom.min(self.height)).min(i64::from(y) + i64::from(from.height));
        for row in first..last {
            let source = (row - i64::from(y)) as usize * from.width as usize * 4;
            let target = (row as usize * self.width as usize + x as usize) * 4;
            self.pixels[target..target + width]
                .copy_from_slice(&from.pixels[source..source + width]);
        }
    }

    /// The colour of a pixel on the canvas.
    pub fn colour_at(&self, x: u32, y: u32) -> u32 {
        let at = (y as usize * self.width as usize + x as usize) * 4;
        let pixel = &self.pixels[at..at + 3];
        u32::from_le_bytes([pixel[0], pixel[1], pixel[2], 0])
    }

    pub fn fill(&mut self, rect: Rect, rgb: u32) {
        let right = rect.x.saturating_add(rect.width).min(self.width) as usize;
        let [b, g, r, _] = rgb.to_le_bytes();
        for y in rect.y..rect.y.saturating_add(rect.height).min(self.height) {
            let row = y as usize * self.width as usize;
            let (start, end) = (row + rect.x as usize, row + right);
            if start < end {
                for pixel in self.pixels[start * 4..end * 4].chunks_exact_mut(4) {
                    pixel[..3].copy_from_slice(&[b, g, r]);
                }
            }
        }
    }

    /// Draws one line of text with its top left corner at `x`, `y`.
    pub fn text(&mut self, font: &Font, text: &str, x: u32, y: u32, size: f32, rgb: u32) {
        let ascent = font
            .font
            .horizontal_line_metrics(size)
            .map_or(size, |m| m.ascent);
        let baseline = i64::from(y) + ascent.round() as i64;
        let mut pen = x as f32;
        for character in text.chars() {
            let drawn = font.glyph(character, size);
            let (glyph, coverage) = &*drawn;
            if glyph.width > 0 {
                let left = pen.round() as i64 + i64::from(glyph.xmin);
                let top = baseline - glyph.height as i64 - i64::from(glyph.ymin);
                for (row, line) in (top..).zip(coverage.chunks_exact(glyph.width)) {
                    for (column, &value) in (left..).zip(line) {
                        self.paint(column, row, rgb, value);
                    }
                }
            }
            pen += glyph.advance_width;
        }
    }
}

/// The screen of this device, in pixels, as its profile says.
pub fn screen_size() -> (u32, u32) {
    let profile = rd_interfaces::device::profile();
    (profile.width, profile.height)
}

/// Text centred on `x`.
pub fn centred(canvas: &mut Canvas, font: &Font, text: &str, x: u32, y: u32, size: f32, rgb: u32) {
    let left = x.saturating_sub(font.width(text, size) / 2);
    canvas.text(font, text, left, y, size, rgb);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixel(canvas: &Canvas, x: u32, y: u32) -> u32 {
        let at = ((y * canvas.width + x) * 4) as usize;
        u32::from_le_bytes(canvas.pixels[at..at + 4].try_into().unwrap())
    }

    #[test]
    fn rectangles_are_clipped_and_hit_tested() {
        let mut canvas = Canvas::new(4, 4);
        canvas.fill(Rect::new(2, 2, 100, 100), 0x0011_2233);
        assert_eq!(pixel(&canvas, 3, 3), 0x0011_2233);
        assert_eq!(pixel(&canvas, 1, 3), 0);

        let rect = Rect::new(2, 2, 3, 3);
        assert!(rect.contains(2, 4));
        assert!(!rect.contains(5, 2));
        assert!(!rect.contains(-1, 2));
    }

    #[test]
    fn only_differences_are_reported_and_near_ones_together() {
        let size = (4, NEAR + 8);
        let before = vec![0; 4 * 4 * size.1 as usize];
        let mut after = before.clone();
        assert!(changes(&before, &after, size).is_empty());
        let far = 2 + NEAR + 1;
        for (x, y) in [(1, 0), (2, 1), (3, far)] {
            after[(y as usize * 4 + x) * 4] = 1;
        }
        assert_eq!(
            changes(&before, &after, size),
            [Rect::new(1, 0, 2, 2), Rect::new(3, far, 1, 1)]
        );
        // One row nearer, and they are sent as one.
        after[(far as usize * 4 + 3) * 4] = 0;
        after[((far as usize - 1) * 4 + 3) * 4] = 1;
        assert_eq!(changes(&before, &after, size), [Rect::new(1, 0, 3, far)]);
        assert_eq!(changes(&[], &after, (4, 4)), [Rect::new(0, 0, 4, 4)]);
    }

    #[test]
    fn coverage_blends_between_the_colours() {
        assert_eq!(blend(10, 200, 0), 10);
        assert_eq!(blend(10, 200, 255), 200);
        assert_eq!(blend(0, 255, 128), 128);
    }

    /// Uses the font the image ships, which the development container also has.
    #[cfg(target_os = "linux")]
    #[test]
    fn text_marks_pixels_and_stays_inside() {
        let font = Font::load("/usr/share/fonts/opentype/inter/Inter-Regular.otf").unwrap();
        let mut canvas = Canvas::new(40, 20);
        canvas.text(&font, "Hi", 0, 0, 16.0, 0x00FF_FFFF);
        assert!(canvas.pixels.contains(&255));
        assert!(font.width("Hi", 16.0) > font.width("i", 16.0));
        canvas.text(&font, "clipped text", 30, 15, 40.0, 0x00FF_FFFF);
    }
}
