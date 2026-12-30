//! JPEG, which thumbnails are kept as. A large one is decoded at a half, a quarter or an eighth
//! of its size, which takes far less memory and time than decoding it and then shrinking it.

use super::{LONGEST, MOST, Picture};
use jpeg_encoder::{ColorType, Encoder};
use std::io::Cursor;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;
use zune_jpeg::{JpegDecoder, JpegScale};

/// Of 100. Higher takes much more room for a difference hardly seen at a thumbnail's size.
const QUALITY: u8 = 85;

/// A JPEG with a longer side than this is not opened: an eighth of it would still be too large.
const WIDEST: usize = 8 * LONGEST as usize;

pub(super) fn options() -> DecoderOptions {
    DecoderOptions::default()
        .set_max_width(WIDEST)
        .set_max_height(WIDEST)
        .jpeg_set_out_colorspace(ColorSpace::RGB)
}

/// What to divide the sides by while decoding: the least that leaves a picture small enough to
/// keep, or, if only `enough` pixels of the longer side are wanted, the most that still gives them.
fn divisor(width: usize, height: usize, enough: Option<u32>) -> Option<usize> {
    let long = width.max(height);
    let fits = |by: &usize| {
        long.div_ceil(*by) <= LONGEST as usize
            && width.div_ceil(*by) as u64 * height.div_ceil(*by) as u64 <= MOST
    };
    let mut fitting = [1, 2, 4, 8].into_iter().filter(fits);
    let largest = fitting.next()?;
    let wanted = |by: &usize| enough.is_some_and(|pixels| long / by >= pixels as usize);
    Some(fitting.take_while(wanted).last().unwrap_or(largest))
}

impl Picture {
    /// The picture as a JPEG file, which loses a little. `None` if a side is over 65535 pixels
    /// or there is no picture.
    pub fn encode_jpeg(&self) -> Option<Vec<u8>> {
        let rgb: Vec<u8> = self
            .pixels
            .iter()
            .flat_map(|pixel| {
                let [_, red, green, blue] = pixel.to_be_bytes();
                [red, green, blue]
            })
            .collect();
        let width = u16::try_from(self.width).ok()?;
        let height = u16::try_from(self.height).ok()?;
        let mut file = Vec::new();
        let mut encoder = Encoder::new(&mut file, QUALITY);
        encoder.set_optimized_huffman_tables(true);
        encoder.encode(&rgb, width, height, ColorType::Rgb).ok()?;
        Some(file)
    }

    pub(super) fn decode_jpeg(file: &[u8], enough: Option<u32>) -> Option<Self> {
        let mut decoder = JpegDecoder::new_with_options(Cursor::new(file), options());
        decoder.decode_headers().ok()?;
        let info = decoder.info()?;
        let (width, height) = (usize::from(info.width), usize::from(info.height));
        // A progressive one is held whole while it is decoded, however small it comes out.
        let by = if info.sof.is_progressive() {
            (width as u64 * height as u64 <= MOST).then_some(1)?
        } else {
            divisor(width, height, enough)?
        };
        let scale = match by {
            2 => Some(JpegScale::Half),
            4 => Some(JpegScale::Quarter),
            8 => Some(JpegScale::Eighth),
            _ => None,
        };
        if let Some(scale) = scale {
            decoder.set_options(options().jpeg_set_scale(scale));
        }
        let pixels = decoder.decode().ok()?;
        let (width, height) = (width.div_ceil(by), height.div_ceil(by));
        let pixels: Vec<u32> = pixels
            .as_chunks::<3>()
            .0
            .iter()
            .map(|p| u32::from_be_bytes([0, p[0], p[1], p[2]]))
            .collect();
        (pixels.len() == width * height).then(|| Self::fitted(width as u32, height as u32, pixels))
    }
}
