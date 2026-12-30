//! A picture drawn once and then laid over others wherever it is wanted, which is what keeps
//! moving things cheap.

use crate::Canvas;

/// Pixels with their colour already weighted by how much they cover, the fourth byte.
pub struct Sprite {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

impl Sprite {
    /// Records what `draw` draws on a clear canvas of this size. It is drawn twice, on black
    /// and on white: how much the two differ is how much shows through.
    pub fn render(width: u32, height: u32, draw: impl Fn(&mut Canvas)) -> Self {
        let mut black = Canvas::new(width, height);
        draw(&mut black);
        let mut white = Canvas::new(width, height);
        white.pixels.fill(255);
        draw(&mut white);
        let mut pixels = black.pixels;
        for (pixel, other) in pixels
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(white.pixels.as_chunks::<4>().0.iter())
        {
            pixel[3] = 255 - other[1].saturating_sub(pixel[1]);
        }
        Self {
            width,
            height,
            pixels,
        }
    }
}

impl Canvas {
    /// Lays a sprite with its top left corner at `x`, `y`, which may be off the canvas.
    pub fn stamp(&mut self, sprite: &Sprite, x: i32, y: i32) {
        let clip = |at: i32, length: u32, limit: u32| {
            let first = at.min(0).unsigned_abs().min(length);
            let last = (i64::from(limit) - i64::from(at)).clamp(0, i64::from(length)) as u32;
            first..last.max(first)
        };
        let columns = clip(x, sprite.width, self.width);
        // Wholly off to a side.
        if columns.is_empty() {
            return;
        }
        for row in clip(y, sprite.height, self.height) {
            let from = (row * sprite.width + columns.start) as usize * 4;
            let to = ((y + row as i32) as u32 * self.width) as i64 + i64::from(x);
            let to = (to + i64::from(columns.start)) as usize * 4;
            let length = columns.len() * 4;
            let source = &sprite.pixels[from..from + length];
            let target = &mut self.pixels[to..to + length];
            for (under, over) in target
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(source.as_chunks::<4>().0.iter())
            {
                match over[3] {
                    0 => {}
                    255 => under[..3].copy_from_slice(&over[..3]),
                    alpha => {
                        let left = 255 - u32::from(alpha);
                        for (under, &over) in under[..3].iter_mut().zip(over) {
                            let kept = (u32::from(*under) * left + 127) / 255;
                            *under = over.saturating_add(kept as u8);
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Rect;

    #[test]
    fn a_sprite_looks_as_if_drawn_in_place() {
        let draw = |canvas: &mut Canvas, x| {
            canvas.round(Rect::new(x, 0, 12, 12), 5.0, 0x00E8_6A3C, 120);
            canvas.circle(x + 6, 6, 3, 0x00FF_FFFF);
        };
        let mut wanted = Canvas::new(20, 12);
        wanted.fill(Rect::new(0, 0, 20, 12), 0x0017_1426);
        let mut got = wanted.clone();
        draw(&mut wanted, 4);
        got.stamp(&Sprite::render(12, 12, |c| draw(c, 0)), 4, 0);
        let near = |(a, b): (&u8, &u8)| a.abs_diff(*b) <= 2;
        assert!(wanted.pixels().iter().zip(got.pixels()).all(near));
        // Off every edge is harmless.
        let sprite = Sprite::render(12, 12, |c| draw(c, 0));
        for at in [(-30, 0), (30, 0), (-6, -6), (16, 8)] {
            got.stamp(&sprite, at.0, at.1);
        }
    }
}
