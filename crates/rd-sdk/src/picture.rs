//! Pictures as files. PNG, JPEG and 24-bit BMP are read; BMP is written.

use rd_ui::{Canvas, Rect};
use std::io::Cursor;
use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;

const HEADER: usize = 54;
/// No side of a picture kept is longer than this.
const LONGEST: u32 = 4096;
/// A PNG or JPEG of more pixels is not decoded: an application has little memory.
const MOST: u64 = 24_000_000;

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

    /// Reads a PNG, a JPEG or what [`Picture::encode`] writes, whatever the file is called;
    /// `None` for anything else. A side over 4096 pixels is halved until it is not.
    pub fn decode(file: &[u8]) -> Option<Self> {
        match file {
            [0x89, b'P', b'N', b'G', ..] => Self::decode_png(file),
            [0xFF, 0xD8, 0xFF, ..] => Self::decode_jpeg(file),
            _ => Self::decode_bmp(file),
        }
    }

    fn decode_png(file: &[u8]) -> Option<Self> {
        let limits = png::Limits {
            bytes: MOST as usize,
        };
        let mut decoder = png::Decoder::new_with_limits(Cursor::new(file), limits);
        // Palettes and fewer or more than eight bits all become eight bits.
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = decoder.read_info().ok()?;
        let (width, height) = reader.info().size();
        if u64::from(width) * u64::from(height) > MOST {
            return None;
        }
        let mut bytes = vec![0; reader.output_buffer_size()?];
        let channels = reader.next_frame(&mut bytes).ok()?.color_type.samples();
        // What shows through is put on white.
        let over = |colour: u8, alpha: u8| {
            let (colour, alpha) = (u32::from(colour), u32::from(alpha));
            (colour * alpha + 255 * (255 - alpha)) / 255
        };
        let pixels = bytes.chunks_exact(channels).map(|p| {
            let (r, g, b, a) = match *p {
                [grey] => (grey, grey, grey, 255),
                [grey, a] => (grey, grey, grey, a),
                [r, g, b] => (r, g, b, 255),
                [r, g, b, a] => (r, g, b, a),
                _ => (0, 0, 0, 255),
            };
            over(r, a) << 16 | over(g, a) << 8 | over(b, a)
        });
        Some(Self::fitted(width, height, pixels.collect()))
    }

    fn decode_jpeg(file: &[u8]) -> Option<Self> {
        let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGB);
        let mut decoder = JpegDecoder::new_with_options(Cursor::new(file), options);
        decoder.decode_headers().ok()?;
        let (width, height) = decoder.dimensions()?;
        if width as u64 * height as u64 > MOST {
            return None;
        }
        let pixels = decoder
            .decode()
            .ok()?
            .as_chunks::<3>()
            .0
            .iter()
            .map(|p| u32::from_be_bytes([0, p[0], p[1], p[2]]))
            .collect();
        Some(Self::fitted(width as u32, height as u32, pixels))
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

    fn decode_bmp(file: &[u8]) -> Option<Self> {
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
            .flat_map(|row| row[..width as usize * 3].as_chunks::<3>().0.iter())
            .map(|p| u32::from_le_bytes([p[0], p[1], p[2], 0]))
            .collect();
        Some(Self {
            width,
            height,
            pixels,
        })
    }

    /// Draws it in `area` at `zoom` percent of the size that fits, moved by `pan` from the middle.
    pub fn draw_zoomed(&self, canvas: &mut Canvas, area: Rect, zoom: u32, pan: (i32, i32)) {
        let fits = (f64::from(area.width) / f64::from(self.width))
            .min(f64::from(area.height) / f64::from(self.height));
        let scale = fits * f64::from(zoom.max(1)) / 100.0;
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

    fn png_of(width: u32, height: u32, colour: png::ColorType, bytes: &[u8]) -> Vec<u8> {
        let mut file = Vec::new();
        let mut encoder = png::Encoder::new(&mut file, width, height);
        encoder.set_color(colour);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(bytes).unwrap();
        writer.finish().unwrap();
        file
    }

    #[test]
    fn a_png_is_read_with_what_shows_through_on_white() {
        let file = png_of(2, 1, png::ColorType::Rgba, &[10, 20, 30, 255, 0, 0, 0, 0]);
        let picture = Picture::decode(&file).unwrap();
        assert_eq!(picture.pixels, [0x000A_141E, 0x00FF_FFFF]);
        assert_eq!(Picture::decode(&file[..20]), None);
    }

    #[test]
    fn a_long_picture_is_made_smaller() {
        let file = png_of(5000, 2, png::ColorType::Grayscale, &[7; 10_000]);
        let picture = Picture::decode(&file).unwrap();
        assert_eq!((picture.width, picture.height), (2500, 1));
        assert_eq!(picture.pixels.len(), 2500);
    }

    #[test]
    fn a_jpeg_is_read() {
        let mut file = Vec::new();
        let encoder = jpeg_encoder::Encoder::new(&mut file, 100);
        let red = [255, 0, 0].repeat(64);
        encoder
            .encode(&red, 8, 8, jpeg_encoder::ColorType::Rgb)
            .unwrap();
        let picture = Picture::decode(&file).unwrap();
        assert_eq!((picture.width, picture.height), (8, 8));
        let pixel = picture.pixels[0];
        assert!(pixel >> 16 > 250 && pixel & 0xFFFF < 0x0505, "{pixel:06x}");
        assert_eq!(Picture::decode(&file[..10]), None);
    }
}
