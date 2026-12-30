//! Light, shade and the other effects.

use super::Canvas;
use super::Ink;
use super::paint::{distance, dithered, level, mix};
use crate::Rect;
use rd_interfaces::device::{sized, sizedf};

impl Canvas {
    /// For a window seen through: keeps `card` opaque and makes the rest a shade that hides
    /// `dim` out of 255 of what is beneath.
    pub fn veil(&mut self, card: Rect, radius: f32, dim: u8) {
        let (width, height) = self.size();
        self.each(Rect::new(0, 0, width, height), |canvas, x, y| {
            let edge = distance(card, radius, x as f32 + 0.5, y as f32 + 0.5);
            let inside = (0.5 - edge).clamp(0.0, 1.0);
            let alpha = inside + f32::from(dim) / 255.0 * (1.0 - inside);
            let share = if alpha > 0.0 { inside / alpha } else { 0.0 };
            let at = (y as usize * width as usize + x as usize) * 4;
            for channel in &mut canvas.pixels[at..at + 3] {
                *channel = (f32::from(*channel) * share).round() as u8;
            }
            canvas.pixels[at + 3] = level(alpha);
        });
    }

    /// For a window seen through: keeps these rounded rectangles opaque and clears the rest.
    pub fn keep_only(&mut self, solid: &[(Rect, f32)]) {
        let (width, height) = self.size();
        self.each(Rect::new(0, 0, width, height), |canvas, x, y| {
            let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
            let inside = |&(area, radius): &(Rect, f32)| 0.5 - distance(area, radius, cx, cy);
            let cover = solid.iter().map(inside).fold(0.0, f32::max);
            let at = (y as usize * width as usize + x as usize) * 4;
            if cover <= 0.0 {
                canvas.pixels[at..at + 4].fill(0);
            } else {
                canvas.pixels[at + 3] = level(cover.min(1.0));
            }
        });
    }

    /// The system's mark, an R of round strokes, about `centre`.
    pub fn monogram(&mut self, centre: (u32, u32), colour: u32, accent: u32) {
        let (x, y) = (centre.0 as i32, centre.1 as i32);
        let (width, height) = self.size();
        let mut ink = Ink::new(width, height);
        let mut stroke = |canvas: &mut Self, points: &[(i32, i32)], colour| {
            ink.clear();
            for pair in points.windows(2) {
                let at = |(dx, dy): (i32, i32)| {
                    let scaled = |d: i32| sizedf(d as f32) as i32;
                    (x + scaled(dx), y + scaled(dy))
                };
                canvas.line(&mut ink, at(pair[0]), at(pair[1]), sized(11), colour);
            }
        };
        stroke(self, &[(-36, -60), (-36, 60)], colour);
        let mut bowl = vec![(-36, -60)];
        bowl.extend((0u8..=12).map(|step| {
            let (sin, cos) = (std::f32::consts::PI * f32::from(step) / 12.0).sin_cos();
            (10 + (34.0 * sin) as i32, -26 - (34.0 * cos) as i32)
        }));
        bowl.push((-36, 8));
        stroke(self, &bowl, colour);
        stroke(self, &[(2, 8), (42, 60)], accent);
    }

    /// An arc of a ring, brightest at `head` and fading out over `length` behind it. Both are
    /// in turns, clockwise from the right.
    pub fn comet(
        &mut self,
        centre: (u32, u32),
        radius: f32,
        half_width: f32,
        head: f32,
        length: f32,
        rgb: u32,
    ) {
        let reach = (radius + half_width).ceil() as u32 + 1;
        let area = Rect::new(
            centre.0.saturating_sub(reach),
            centre.1.saturating_sub(reach),
            reach * 2,
            reach * 2,
        );
        self.each(area, |canvas, x, y| {
            let dx = x as f32 + 0.5 - centre.0 as f32;
            let dy = y as f32 + 0.5 - centre.1 as f32;
            let across = 0.5 + half_width - (dx.hypot(dy) - radius).abs();
            if across <= 0.0 {
                return;
            }
            let behind = (head - dy.atan2(dx) / std::f32::consts::TAU).rem_euclid(1.0);
            let near = (1.0 - behind / length).max(0.0);
            canvas.paint(
                x.into(),
                y.into(),
                rgb,
                level(across.min(1.0) * near * near),
            );
        });
    }

    /// Turns light drawn on black into a picture to lay over another: black lets everything
    /// through. `opacity` out of 255 fades the whole.
    pub fn key_out(&mut self, opacity: u8) {
        for pixel in self.pixels.as_chunks_mut::<4>().0.iter_mut() {
            let strength = pixel[0].max(pixel[1]).max(pixel[2]);
            if strength > 0 {
                for channel in &mut pixel[..3] {
                    *channel = (u32::from(*channel) * 255 / u32::from(strength)) as u8;
                }
            }
            pixel[3] = (u32::from(strength) * u32::from(opacity) / 255) as u8;
        }
    }

    /// For a window seen through: a cover of `rgb` with a round hole in it, whose soft edge is
    /// `soft` pixels wide and lit with `rim`.
    pub fn iris(&mut self, centre: (u32, u32), radius: f32, soft: f32, rgb: u32, rim: u32) {
        let (width, height) = self.size();
        let (clear, solid) = ((radius - soft).max(0.0), radius + soft);
        for y in 0..height {
            let dy = y as f32 + 0.5 - centre.1 as f32;
            for x in 0..width {
                let dx = x as f32 + 0.5 - centre.0 as f32;
                let square = dx * dx + dy * dy;
                let pixel = if square >= solid * solid {
                    let [b, g, r, _] = rgb.to_le_bytes();
                    [b, g, r, 255]
                } else if radius > soft && square <= clear * clear {
                    [0; 4]
                } else {
                    let out = (square.sqrt() - radius) / soft;
                    // Comes up as the hole opens, so that it does not start as a blot of light.
                    let lit = (1.0 - out.abs()).max(0.0) * (radius / (2.0 * soft)).clamp(0.0, 1.0);
                    let [b, g, r] = mix(rgb, rim, lit).map(|c| c as u8);
                    let cover = (0.5 + out / 2.0).clamp(0.0, 1.0);
                    [b, g, r, level(cover.max(lit * 0.7))]
                };
                let at = (y as usize * width as usize + x as usize) * 4;
                self.pixels[at..at + 4].copy_from_slice(&pixel);
            }
        }
    }

    /// A soft shadow of a rounded rectangle, falling `spread` pixels below and around it.
    pub fn shadow(&mut self, rect: Rect, radius: f32, spread: u32, alpha: u8) {
        let cast = Rect::new(rect.x, rect.y + spread / 3, rect.width, rect.height);
        let area = Rect::new(
            cast.x.saturating_sub(spread),
            cast.y.saturating_sub(spread),
            cast.width + 2 * spread,
            cast.height + 2 * spread,
        );
        self.each(area, |canvas, x, y| {
            let edge = distance(cast, radius, x as f32 + 0.5, y as f32 + 0.5);
            let near = (1.0 - edge / spread.max(1) as f32).clamp(0.0, 1.0);
            canvas.paint(
                x.into(),
                y.into(),
                0,
                level(near * near * f32::from(alpha) / 255.0),
            );
        });
    }

    /// A round patch of light fading out from its centre.
    pub fn glow(&mut self, centre: (i32, i32), radius: u32, rgb: u32, alpha: u8) {
        let start = |middle: i32| (i64::from(middle) - i64::from(radius)).max(0) as u32;
        let side = radius * 2;
        let area = Rect::new(start(centre.0), start(centre.1), side, side);
        self.each(area, |canvas, x, y| {
            let (dx, dy) = (x as f32 - centre.0 as f32, y as f32 - centre.1 as f32);
            // Not `hypot`, which takes care over sizes that no screen has, and is far slower.
            let square = dx * dx + dy * dy;
            // Beyond the edge nothing changes.
            if square >= (radius as f32) * (radius as f32) {
                return;
            }
            let near = 1.0 - square.sqrt() / radius as f32;
            let smooth = near * near * (3.0 - 2.0 * near);
            let under = canvas.colour_at(x, y);
            let colour = mix(under, rgb, smooth * f32::from(alpha) / 255.0);
            canvas.paint(x.into(), y.into(), dithered(colour, x, y), 255);
        });
    }
}
