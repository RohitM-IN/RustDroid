//! PNG, which is only read.

use super::{MOST, Picture};
use std::io::Cursor;

impl Picture {
    pub(super) fn decode_png(file: &[u8]) -> Option<Self> {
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
}
