//! Pictures as files: 24-bit BMP, which other systems open too.

use rd_ui::{Canvas, Rect};

const HEADER: usize = 54;
/// No side of a picture read is longer than this.
const LONGEST: u32 = 4096;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    width: u32,
    height: u32,
    /// `0xRRGGBB`, top row first.
    pixels: Vec<u32>,
}

/// The bytes of a row, which are a multiple of four.
fn stride(width: u32) -> usize {
    (width as usize * 3).next_multiple_of(4)
}

impl Picture {
    /// What `area` of a canvas shows.
    pub fn of(canvas: &Canvas, area: Rect) -> Self {
        let pixels = (area.y..area.y + area.height)
            .flat_map(|y| (area.x..area.x + area.width).map(move |x| (x, y)))
            .map(|(x, y)| canvas.colour_at(x, y))
            .collect();
        Self {
            width: area.width,
            height: area.height,
            pixels,
        }
    }

    pub fn encode(&self) -> Vec<u8> {
        let size = stride(self.width) * self.height as usize;
        let mut file = b"BM".to_vec();
        let words = [
            (HEADER + size) as u32,
            0,
            HEADER as u32,
            40,
            self.width,
            self.height,
        ];
        words.iter().for_each(|w| file.extend(w.to_le_bytes()));
        // One plane, 24 bits, not compressed.
        file.extend([1, 0, 24, 0]);
        let rest = [0, size as u32, 2835, 2835, 0, 0];
        rest.iter().for_each(|w| file.extend(w.to_le_bytes()));
        // Bottom row first.
        for row in self.pixels.chunks(self.width as usize).rev() {
            let start = file.len();
            row.iter()
                .for_each(|p| file.extend_from_slice(&p.to_le_bytes()[..3]));
            file.resize(start + stride(self.width), 0);
        }
        file
    }

    /// Reads what [`Picture::encode`] writes; `None` for anything else.
    pub fn decode(file: &[u8]) -> Option<Self> {
        let word = |at: usize| Some(u32::from_le_bytes(file.get(at..at + 4)?.try_into().ok()?));
        let (width, height) = (word(18)?, word(22)?);
        let plain = file.starts_with(b"BM")
            && word(10)? == HEADER as u32
            && file.get(28..30)? == [24, 0]
            && word(30)? == 0;
        let sizes = 1..=LONGEST;
        if !plain || !sizes.contains(&width) || !sizes.contains(&height) {
            return None;
        }
        let body = file.get(HEADER..HEADER + stride(width) * height as usize)?;
        let pixels = body
            .chunks_exact(stride(width))
            .rev()
            .flat_map(|row| row[..width as usize * 3].chunks_exact(3))
            .map(|p| u32::from_le_bytes([p[0], p[1], p[2], 0]))
            .collect();
        Some(Self {
            width,
            height,
            pixels,
        })
    }

    /// Draws it in `area` at `zoom` times the size that fits, moved by `pan` from the middle.
    pub fn draw_zoomed(&self, canvas: &mut Canvas, area: Rect, zoom: u32, pan: (i32, i32)) {
        let fits = (f64::from(area.width) / f64::from(self.width))
            .min(f64::from(area.height) / f64::from(self.height));
        let scale = fits * f64::from(zoom.max(1));
        let origin = |room: u32, length: u32, pan: i32| {
            (f64::from(room) - f64::from(length) * scale) / 2.0 + f64::from(pan)
        };
        let left = origin(area.width, self.width, pan.0);
        let top = origin(area.height, self.height, pan.1);
        for y in 0..area.height {
            let row = ((f64::from(y) - top) / scale).floor();
            if row < 0.0 || row >= f64::from(self.height) {
                continue;
            }
            let start = row as usize * self.width as usize;
            for x in 0..area.width {
                let column = ((f64::from(x) - left) / scale).floor();
                if column >= 0.0 && column < f64::from(self.width) {
                    let pixel = self.pixels[start + column as usize];
                    canvas.fill(Rect::new(area.x + x, area.y + y, 1, 1), pixel);
                }
            }
        }
    }

    /// Draws it as large as fits in `area`, keeping its shape, centred across it.
    pub fn draw(&self, canvas: &mut Canvas, area: Rect) {
        let (mut width, mut height) = (area.width, area.width * self.height / self.width);
        if height > area.height {
            (width, height) = (area.height * self.width / self.height, area.height);
        }
        let left = area.x + (area.width - width) / 2;
        for y in 0..height {
            let row = (y * self.height / height) * self.width;
            for x in 0..width {
                let pixel = self.pixels[(row + x * self.width / width) as usize];
                canvas.fill(Rect::new(left + x, area.y + y, 1, 1), pixel);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_is_read_back_and_damage_is_refused() {
        let mut canvas = Canvas::new(8, 8);
        canvas.fill(Rect::new(1, 1, 2, 3), 0x0012_3456);
        let picture = Picture::of(&canvas, Rect::new(0, 0, 5, 4));
        let file = picture.encode();
        assert_eq!(Picture::decode(&file), Some(picture));
        assert_eq!(Picture::decode(&file[..file.len() - 1]), None);
        assert_eq!(Picture::decode(b"BM"), None);
        let mut huge = file.clone();
        huge[18..22].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(Picture::decode(&huge), None);
    }
}
