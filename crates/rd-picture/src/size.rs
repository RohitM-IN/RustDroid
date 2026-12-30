//! How large a picture is, and making it smaller.

use super::{HEADER, Picture, jpeg};
use rd_ui::{Canvas, Rect};
use std::io::Cursor;
use zune_jpeg::JpegDecoder;

impl Picture {
    /// The width and height written in a PNG, JPEG or BMP file, without decoding the picture.
    pub fn measure(file: &[u8]) -> Option<(u32, u32)> {
        match file {
            [0x89, b'P', b'N', b'G', ..] => {
                let reader = png::Decoder::new(Cursor::new(file)).read_info().ok()?;
                Some(reader.info().size())
            }
            [0xFF, 0xD8, 0xFF, ..] => {
                let mut decoder = JpegDecoder::new_with_options(Cursor::new(file), jpeg::options());
                decoder.decode_headers().ok()?;
                let (width, height) = decoder.dimensions()?;
                Some((width as u32, height as u32))
            }
            [b'B', b'M', ..] => {
                let word =
                    |at: usize| Some(u32::from_le_bytes(file.get(at..at + 4)?.try_into().ok()?));
                (word(10)? == HEADER as u32).then_some((word(18)?, word(22)?))
            }
            _ => None,
        }
    }

    /// The picture with no side longer than `most`, keeping its shape.
    pub fn shrunk(&self, most: u32) -> Self {
        let longest = self.width.max(self.height);
        if longest <= most {
            return self.clone();
        }
        let side =
            |length: u32| (u64::from(length) * u64::from(most) / u64::from(longest)).max(1) as u32;
        let area = Rect::new(0, 0, side(self.width), side(self.height));
        let mut canvas = Canvas::new(area.width, area.height);
        self.draw_zoomed(&mut canvas, area, 100, (0, 0));
        Self::of(&canvas, area)
    }
}
