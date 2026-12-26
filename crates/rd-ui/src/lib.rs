//! Just enough drawing for system applications: rectangles, text and hit testing.

#[cfg(target_os = "linux")]
mod window;

#[cfg(target_os = "linux")]
pub use window::{OpenWatch, Window, request_open, wait_open, watch_open};

/// Events topic on which the launcher asks an application to show itself.
pub const OPEN_TOPIC: &str = "ui.open";

pub const FONT_PATH: &str = "/usr/share/rustdroid/font.ttf";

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

pub struct Font(fontdue::Font);

impl Font {
    pub fn load(path: &str) -> std::io::Result<Self> {
        let bytes = std::fs::read(path)?;
        fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default())
            .map(Self)
            .map_err(std::io::Error::other)
    }
}

/// XRGB8888 pixels, little-endian.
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
        if x < 0 || y < 0 || x >= i64::from(self.width) || y >= i64::from(self.height) {
            return;
        }
        let at = (y as usize * self.width as usize + x as usize) * 4;
        for (target, colour) in self.pixels[at..at + 3].iter_mut().zip(rgb.to_le_bytes()) {
            *target = blend(*target, colour, coverage);
        }
    }

    pub fn fill(&mut self, rect: Rect, rgb: u32) {
        for y in rect.y..rect.y.saturating_add(rect.height).min(self.height) {
            for x in rect.x..rect.x.saturating_add(rect.width).min(self.width) {
                self.paint(x.into(), y.into(), rgb, 255);
            }
        }
    }

    /// Draws one line of text with its top left corner at `x`, `y`.
    pub fn text(&mut self, font: &Font, text: &str, x: u32, y: u32, size: f32, rgb: u32) {
        let ascent = font
            .0
            .horizontal_line_metrics(size)
            .map_or(size, |m| m.ascent);
        let baseline = i64::from(y) + ascent.round() as i64;
        let mut pen = x as f32;
        for character in text.chars() {
            let (glyph, coverage) = font.0.rasterize(character, size);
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
    fn coverage_blends_between_the_colours() {
        assert_eq!(blend(10, 200, 0), 10);
        assert_eq!(blend(10, 200, 255), 200);
        assert_eq!(blend(0, 255, 128), 128);
    }

    /// Uses the font the image ships, which the development container also has.
    #[cfg(target_os = "linux")]
    #[test]
    fn text_marks_pixels_and_stays_inside() {
        let font = Font::load("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf").unwrap();
        let mut canvas = Canvas::new(40, 20);
        canvas.text(&font, "Hi", 0, 0, 16.0, 0x00FF_FFFF);
        assert!(canvas.pixels.contains(&255));
        canvas.text(&font, "clipped text", 30, 15, 40.0, 0x00FF_FFFF);
    }
}
