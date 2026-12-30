//! The one format written, and read back.

use super::{LONGEST, Picture};

const HEADER: usize = 54;

/// The bytes of a row, which are a multiple of four.
fn stride(width: u32) -> usize {
    (width as usize * 3).next_multiple_of(4)
}

impl Picture {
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

    pub(super) fn decode_bmp(file: &[u8]) -> Option<Self> {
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
}
