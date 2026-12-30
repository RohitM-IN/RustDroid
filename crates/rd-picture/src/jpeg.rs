//! JPEG, which thumbnails are kept as.

use super::{MOST, Picture};
use jpeg_encoder::{ColorType, Encoder};
use std::io::Cursor;
use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;

/// Of 100. Higher takes much more room for a difference hardly seen at a thumbnail's size.
const QUALITY: u8 = 85;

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

    pub(super) fn decode_jpeg(file: &[u8]) -> Option<Self> {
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
}
