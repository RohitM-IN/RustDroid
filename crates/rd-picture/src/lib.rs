//! Pictures as files. PNG, JPEG and 24-bit BMP are read; BMP and JPEG are written.

mod bmp;
mod decode;
mod draw;
mod jpeg;
mod size;
#[cfg(test)]
mod tests;

use rd_ui::{Canvas, Rect};

/// The length of a BMP file before its pixels.
const HEADER: usize = 54;
/// No side of a picture kept is longer than this.
const LONGEST: u32 = 4096;
/// No more pixels than this are decoded: an application has little memory.
const MOST: u64 = 24_000_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    width: u32,
    height: u32,
    /// `0xRRGGBB`, top row first.
    pixels: Vec<u32>,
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

    /// Reads a PNG, a JPEG or what [`Picture::encode`] writes, whatever the file is called;
    /// `None` for anything else. A side over 4096 pixels is halved until it is not, and a large
    /// JPEG is decoded at a fraction of its size.
    pub fn decode(file: &[u8]) -> Option<Self> {
        match file {
            [0x89, b'P', b'N', b'G', ..] => Self::decode_png(file),
            [0xFF, 0xD8, 0xFF, ..] => Self::decode_jpeg(file, None),
            _ => Self::decode_bmp(file),
        }
    }

    /// A picture with no side longer than `most`, from what [`Picture::decode`] reads. Takes less
    /// than decoding the whole of a JPEG and then shrinking it.
    pub fn thumbnail(file: &[u8], most: u32) -> Option<Self> {
        let full = match file {
            [0xFF, 0xD8, 0xFF, ..] => Self::decode_jpeg(file, Some(most)),
            _ => Self::decode(file),
        };
        Some(full?.shrunk(most))
    }

    /// The picture, made small enough to keep.
    fn fitted(width: u32, height: u32, pixels: Vec<u32>) -> Self {
        let step = width.max(height).div_ceil(LONGEST) as usize;
        if step <= 1 {
            return Self {
                width,
                height,
                pixels,
            };
        }
        let kept: Vec<u32> = pixels
            .chunks(width as usize)
            .step_by(step)
            .flat_map(|row| row.iter().step_by(step).copied())
            .collect();
        Self {
            width: width.div_ceil(step as u32),
            height: height.div_ceil(step as u32),
            pixels: kept,
        }
    }
}
