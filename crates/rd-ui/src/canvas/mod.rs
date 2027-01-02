//! Pixels being drawn on.

mod effects;
mod paint;
mod sprite;
#[cfg(test)]
mod tests;

pub use paint::Ink;
pub use sprite::Sprite;

use super::font::Font;
use super::rect::Rect;

/// Unchanged rows that two changed areas may have between them and still be taken as one.
pub(super) const NEAR: u32 = 48;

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
        let differs = |(a, b): (&[u8; 4], &[u8; 4])| a != b;
        let pairs = || {
            old.as_chunks::<4>()
                .0
                .iter()
                .zip(new.as_chunks::<4>().0.iter())
        };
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
pub(super) fn blend(under: u8, colour: u8, coverage: u8) -> u8 {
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

    /// A picture made elsewhere. `None` if the pixels are not as many as the size takes.
    pub fn from_pixels(width: u32, height: u32, pixels: Vec<u8>) -> Option<Self> {
        (pixels.len() == width as usize * height as usize * 4).then_some(Self {
            width,
            height,
            pixels,
        })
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

    /// Moves what is in `area` `dx` pixels to the right, or left if negative, within it, and
    /// fills what it leaves with `rgb`.
    pub fn shift(&mut self, area: Rect, dx: i32, rgb: u32) {
        let right = area.x.saturating_add(area.width).min(self.width);
        let width = right.saturating_sub(area.x);
        let moved = dx.unsigned_abs().min(width);
        let kept = (width - moved) as usize * 4;
        for y in area.y..area.y.saturating_add(area.height).min(self.height) {
            let start = (y * self.width + area.x) as usize * 4;
            let by = moved as usize * 4;
            let (from, to) = if dx > 0 {
                (start, start + by)
            } else {
                (start + by, start)
            };
            self.pixels.copy_within(from..from + kept, to);
        }
        let left = if dx > 0 {
            area.x
        } else {
            area.x + width - moved
        };
        self.fill(Rect::new(left, area.y, moved, area.height), rgb);
    }

    /// As [`Canvas::shift`], `dy` pixels down, or up if negative.
    pub fn shift_down(&mut self, area: Rect, dy: i32, rgb: u32) {
        let right = area.x.saturating_add(area.width).min(self.width);
        let width = right.saturating_sub(area.x) as usize * 4;
        let end = area.y.saturating_add(area.height).min(self.height);
        let moved = dy.unsigned_abs().min(end.saturating_sub(area.y));
        let kept = end.saturating_sub(area.y) - moved;
        for step in 0..kept {
            // From the far side, so that no row is read after it is written.
            let (from, to) = if dy > 0 {
                let from = area.y + kept - 1 - step;
                (from, from + moved)
            } else {
                (area.y + moved + step, area.y + step)
            };
            let start = (from * self.width + area.x) as usize * 4;
            let target = (to * self.width + area.x) as usize * 4;
            self.pixels.copy_within(start..start + width, target);
        }
        let top = if dy > 0 { area.y } else { area.y + kept };
        self.fill(
            Rect::new(area.x, top, right.saturating_sub(area.x), moved),
            rgb,
        );
    }

    /// Lays the rightmost `shown` columns of another canvas against the left edge, with its top
    /// at row `y`: a panel part of the way in from the side.
    pub fn slide_in(&mut self, from: &Canvas, shown: u32, y: u32) {
        let shown = shown.min(from.width).min(self.width);
        let skipped = (from.width - shown) as usize * 4;
        let width = shown as usize * 4;
        for row in 0..from.height.min(self.height.saturating_sub(y)) {
            let source = row as usize * from.width as usize * 4 + skipped;
            let target = (row + y) as usize * self.width as usize * 4;
            self.pixels[target..target + width]
                .copy_from_slice(&from.pixels[source..source + width]);
        }
    }

    /// One page of the same size giving way to another, `so_far` of 1000 of the way. Going
    /// on, `new` comes in from the right over `old`, which gives way more slowly; going
    /// `back`, `old` leaves to the right and uncovers `new`.
    pub fn pass(&mut self, old: &Canvas, new: &Canvas, so_far: u32, back: bool) {
        let (width, height) = (self.width, self.height);
        if old.size() != (width, height) || new.size() != (width, height) {
            return;
        }
        let far = width * so_far.min(1000) / 1000;
        // The page on top, where its left edge is, the one under it and how far left it is.
        let (top, left, under, shift) = if back {
            (old, far, new, (width - far) / 4)
        } else {
            (new, width - far, old, far / 4)
        };
        let row = width as usize * 4;
        let (left, shift) = (left as usize * 4, shift as usize * 4);
        for y in 0..height as usize {
            let line = y * row..(y + 1) * row;
            let target = &mut self.pixels[line.clone()];
            target[..left].copy_from_slice(&under.pixels[line.clone()][shift..shift + left]);
            target[left..].copy_from_slice(&top.pixels[line][..row - left]);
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
                for pixel in self.pixels[start * 4..end * 4]
                    .as_chunks_mut::<4>()
                    .0
                    .iter_mut()
                {
                    pixel[..3].copy_from_slice(&[b, g, r]);
                }
            }
        }
    }

    /// Draws one line of text with its top left corner at `x`, `y`.
    pub fn text(&mut self, font: &Font, text: &str, x: u32, y: u32, size: f32, rgb: u32) {
        let ascent = font.ascent(size);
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

#[cfg(test)]
mod passing {
    use super::*;

    #[test]
    fn one_page_gives_way_to_another_either_way() {
        let page = |rgb| {
            let mut canvas = Canvas::new(8, 1);
            canvas.fill(Rect::new(0, 0, 8, 1), rgb);
            canvas
        };
        let (old, new) = (page(1), page(2));
        let seen = |so_far, back| {
            let mut canvas = Canvas::new(8, 1);
            canvas.pass(&old, &new, so_far, back);
            (0..8).map(|x| canvas.colour_at(x, 0)).collect::<Vec<_>>()
        };
        assert_eq!(seen(0, false), [1; 8]);
        assert_eq!(seen(500, false), [1, 1, 1, 1, 2, 2, 2, 2]);
        assert_eq!(seen(500, true), [2, 2, 2, 2, 1, 1, 1, 1]);
        assert_eq!(seen(1000, false), [2; 8]);
        assert_eq!(seen(1000, true), [2; 8]);
    }
}
