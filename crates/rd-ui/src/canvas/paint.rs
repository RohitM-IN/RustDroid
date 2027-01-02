//! Anti-aliased shapes. Everything is described by its distance to the edge, in pixels.

use crate::{Canvas, Rect};

/// Distance from a point to the edge of a rounded rectangle; negative inside.
pub(super) fn distance(rect: Rect, radius: f32, x: f32, y: f32) -> f32 {
    let half = (rect.width as f32 / 2.0, rect.height as f32 / 2.0);
    let radius = radius.min(half.0).min(half.1);
    let dx = (x - rect.x as f32 - half.0).abs() - half.0 + radius;
    let dy = (y - rect.y as f32 - half.1).abs() - half.1 + radius;
    dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - radius
}

/// How much of each pixel one stroke already covers. Segments of a stroke overlap, and blending
/// their soft edges again and again would make the edges hard and ragged.
pub struct Ink(Vec<u8>);

impl Ink {
    pub fn new(width: u32, height: u32) -> Self {
        Self(vec![0; width as usize * height as usize])
    }

    /// Starts another stroke.
    pub fn clear(&mut self) {
        self.0.fill(0);
    }
}

/// Distance from a point to the line between two others.
fn distance_to_line((x, y): (f32, f32), from: (i32, i32), to: (i32, i32)) -> f32 {
    let (ax, ay) = (from.0 as f32, from.1 as f32);
    let (dx, dy) = (to.0 as f32 - ax, to.1 as f32 - ay);
    let length = dx * dx + dy * dy;
    let along = if length == 0.0 {
        0.0
    } else {
        (((x - ax) * dx + (y - ay) * dy) / length).clamp(0.0, 1.0)
    };
    (x - ax - along * dx).hypot(y - ay - along * dy)
}

pub(super) fn level(fraction: f32) -> u8 {
    (fraction.clamp(0.0, 1.0) * 255.0).round() as u8
}

pub(super) fn mix(from: u32, to: u32, fraction: f32) -> [f32; 3] {
    let (from, to) = (from.to_le_bytes(), to.to_le_bytes());
    std::array::from_fn(|i| f32::from(from[i]) + (f32::from(to[i]) - f32::from(from[i])) * fraction)
}

/// Ordered dithering, which hides the bands a gentle gradient would otherwise show. In whole
/// sixteenths: with a fractional offset in floating point, optimised builds drew bright speckles.
pub(super) fn dithered(channels: [f32; 3], x: u32, y: u32) -> u32 {
    const BAYER: [u8; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
    let offset = u32::from(BAYER[(y % 4 * 4 + x % 4) as usize]);
    let byte = |value: f32| (((value * 16.0) as u32 + offset) / 16).min(255) as u8;
    let [b, g, r] = channels;
    u32::from_le_bytes([byte(b), byte(g), byte(r), 0])
}

impl Canvas {
    /// Visits each pixel of an area that is on the canvas.
    pub(super) fn each(&mut self, area: Rect, mut draw: impl FnMut(&mut Self, u32, u32)) {
        let (width, height) = self.size();
        for y in area.y..area.y.saturating_add(area.height).min(height) {
            for x in area.x..area.x.saturating_add(area.width).min(width) {
                draw(self, x, y);
            }
        }
    }

    /// A rounded rectangle. `alpha` out of 255 lets what is beneath show through.
    pub fn round(&mut self, rect: Rect, radius: f32, rgb: u32, alpha: u8) {
        // Only the corners have edges to work out; the rest is wholly inside, and filled by row.
        let side = (radius.ceil() as u32)
            .min(rect.width / 2)
            .min(rect.height / 2);
        let (right, bottom) = (rect.width - side, rect.height - side);
        for row in [0, bottom] {
            for column in [0, right] {
                let corner = Rect::new(rect.x + column, rect.y + row, side, side);
                self.each(corner, |canvas, x, y| {
                    let shape = level(0.5 - distance(rect, radius, x as f32 + 0.5, y as f32 + 0.5));
                    let coverage = u32::from(shape) * u32::from(alpha) / 255;
                    canvas.paint(x.into(), y.into(), rgb, coverage as u8);
                });
            }
        }
        let between = rect.width - 2 * side;
        let flat = [
            Rect::new(rect.x + side, rect.y, between, side),
            Rect::new(rect.x, rect.y + side, rect.width, rect.height - 2 * side),
            Rect::new(rect.x + side, rect.y + bottom, between, side),
        ];
        for area in flat {
            if alpha == 255 {
                self.fill(area, rgb);
            } else {
                self.each(area, |canvas, x, y| {
                    canvas.paint(x.into(), y.into(), rgb, alpha);
                });
            }
        }
    }

    /// Lays `from` with rounded corners at a place that may be partly off the canvas.
    pub fn card_at(&mut self, from: &Canvas, (left, top): (i32, i32), radius: f32) {
        let (width, height) = from.size();
        let whole = Rect::new(0, 0, width, height);
        let (canvas_width, canvas_height) = self.size();
        let shown = |at: i32, length: u32, most: u32| {
            let first = at.clamp(0, most as i32) as u32;
            let last = at.saturating_add(length as i32).clamp(0, most as i32) as u32;
            (first, last - first)
        };
        let (x, across) = shown(left, width, canvas_width);
        let (y, down) = shown(top, height, canvas_height);
        self.each(Rect::new(x, y, across, down), |canvas, x, y| {
            let at = ((x as i32 - left) as u32, (y as i32 - top) as u32);
            let edge = distance(whole, radius, at.0 as f32 + 0.5, at.1 as f32 + 0.5);
            let colour = from.colour_at(at.0, at.1);
            canvas.paint(x.into(), y.into(), colour, level(0.5 - edge));
        });
    }

    /// A rounded rectangle shading from the top colour to the bottom one.
    /// Lays `from`, its top left corner at that of `area`, within the rounded `area`.
    pub fn rounded(&mut self, from: &Canvas, area: Rect, radius: f32) {
        let (width, height) = from.size();
        self.each(area, |canvas, x, y| {
            let at = (x - area.x, y - area.y);
            if at.0 < width && at.1 < height {
                let edge = distance(area, radius, x as f32 + 0.5, y as f32 + 0.5);
                let colour = from.colour_at(at.0, at.1);
                canvas.paint(x.into(), y.into(), colour, level(0.5 - edge));
            }
        });
    }

    pub fn shaded(&mut self, rect: Rect, radius: f32, top: u32, bottom: u32) {
        self.each(rect, |canvas, x, y| {
            let edge = distance(rect, radius, x as f32 + 0.5, y as f32 + 0.5);
            let down = (y - rect.y) as f32 / rect.height as f32;
            let colour = dithered(mix(top, bottom, down), x, y);
            canvas.paint(x.into(), y.into(), colour, level(0.5 - edge));
        });
    }

    pub fn circle(&mut self, x: u32, y: u32, radius: u32, rgb: u32) {
        let side = radius * 2;
        let square = Rect::new(
            x.saturating_sub(radius),
            y.saturating_sub(radius),
            side,
            side,
        );
        self.round(square, radius as f32, rgb, 255);
    }

    /// One round-ended segment of a stroke. `ink` must be of the canvas's size.
    /// Fills what the closed `contours` hold, edges smoothed. With `even_odd` a contour inside
    /// another is a hole; without it, only one that runs the other way is.
    pub fn polygon(&mut self, contours: &[Vec<(f32, f32)>], even_odd: bool, rgb: u32) {
        /// Lines sampled down each row of pixels.
        const DOWN: u32 = 4;
        let (width, height) = self.size();
        let edges: Vec<_> = contours
            .iter()
            .flat_map(|points| points.iter().zip(points.iter().cycle().skip(1)))
            .filter(|(from, to)| from.1 != to.1)
            .collect();
        let all = contours.iter().flatten();
        let (mut top, mut bottom) = (f32::MAX, f32::MIN);
        for &(_, y) in all {
            (top, bottom) = (top.min(y), bottom.max(y));
        }
        let rows = top.max(0.0) as u32..(bottom.ceil().max(0.0) as u32).min(height);
        let mut covered = vec![0.0f32; width as usize];
        let mut crossings: Vec<(f32, i32)> = Vec::new();
        for row in rows {
            covered.fill(0.0);
            for sample in 0..DOWN {
                let y = row as f32 + (sample as f32 + 0.5) / DOWN as f32;
                crossings.clear();
                for &(&(x0, y0), &(x1, y1)) in &edges {
                    if (y0 <= y) != (y1 <= y) {
                        let x = x0 + (y - y0) / (y1 - y0) * (x1 - x0);
                        crossings.push((x, if y1 > y0 { 1 } else { -1 }));
                    }
                }
                crossings.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut winding = 0;
                for pair in crossings.windows(2) {
                    winding += pair[0].1;
                    let inside = if even_odd {
                        winding % 2 != 0
                    } else {
                        winding != 0
                    };
                    if !inside {
                        continue;
                    }
                    let from = pair[0].0.clamp(0.0, width as f32);
                    let to = pair[1].0.clamp(0.0, width as f32);
                    for x in from as u32..(to.ceil() as u32).min(width) {
                        let part = to.min(x as f32 + 1.0) - from.max(x as f32);
                        covered[x as usize] += part.max(0.0) / DOWN as f32;
                    }
                }
            }
            for (x, &part) in covered.iter().enumerate() {
                if part > 0.0 {
                    let level = (part.min(1.0) * 255.0).round() as u8;
                    self.paint(x as i64, row.into(), rgb, level);
                }
            }
        }
    }

    pub fn line(&mut self, ink: &mut Ink, from: (i32, i32), to: (i32, i32), radius: u32, rgb: u32) {
        let reach = radius as i32 + 1;
        let start = |a: i32, b: i32| (a.min(b) - reach).max(0) as u32;
        let end = |a: i32, b: i32| (a.max(b) + reach).max(0) as u32;
        let (left, top) = (start(from.0, to.0), start(from.1, to.1));
        let area = Rect::new(
            left,
            top,
            end(from.0, to.0).saturating_sub(left),
            end(from.1, to.1).saturating_sub(top),
        );
        let width = self.size().0 as usize;
        self.each(area, |canvas, x, y| {
            let centre = (x as f32 + 0.5, y as f32 + 0.5);
            let wanted = level(0.5 + radius as f32 - distance_to_line(centre, from, to));
            let covered = &mut ink.0[y as usize * width + x as usize];
            if wanted > *covered {
                // Adds just enough for the total to equal one blend at `wanted`.
                let more = u32::from(wanted - *covered) * 255 / u32::from(255 - *covered);
                canvas.paint(x.into(), y.into(), rgb, more as u8);
                *covered = wanted;
            }
        });
    }

    /// Puts an RGBA picture, `width` pixels across, with its top left corner at `x`, `y`.
    pub fn copy_rgba(&mut self, x: u32, y: u32, width: u32, rgba: &[u8]) {
        let (across, down) = self.size();
        if width == 0 || x >= across {
            return;
        }
        let shown = width.min(across - x) as usize;
        let rows = rgba.chunks_exact(width as usize * 4);
        for (row, line) in (y..down).zip(rows) {
            let at = (row as usize * across as usize + x as usize) * 4;
            let target = &mut self.pixels[at..at + shown * 4];
            for (to, from) in target
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(line.as_chunks::<4>().0.iter())
            {
                to[..3].copy_from_slice(&[from[2], from[1], from[0]]);
            }
        }
    }

    /// The outline of a circle. `alpha` out of 255 lets what is beneath show through.
    pub fn ring(&mut self, centre: (u32, u32), radius: f32, half_width: f32, rgb: u32, alpha: u8) {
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
            if across > 0.0 {
                let coverage = across.min(1.0) * f32::from(alpha) / 255.0;
                canvas.paint(x.into(), y.into(), rgb, level(coverage));
            }
        });
    }

    /// A "back" arrow head in the middle of an area.
    pub fn chevron_left(&mut self, area: Rect, rgb: u32) {
        let (left, middle) = (area.x + area.width / 2 - 10, area.y + area.height / 2);
        for step in 0..16 {
            self.circle(left + step, middle - step, 4, rgb);
            self.circle(left + step, middle + step, 4, rgb);
        }
    }

    /// Fills the canvas, shading from the top colour to the bottom one.
    pub fn gradient(&mut self, top: u32, bottom: u32) {
        let (width, height) = self.size();
        let row = width as usize * 4;
        for (y, pixels) in (0..height).zip(self.pixels.chunks_exact_mut(row.max(4))) {
            let colour = mix(top, bottom, y as f32 / height as f32);
            // The dithering repeats every four pixels, so those are worked out once a row.
            let mut four = [0; 16];
            for (x, pixel) in (0..4).zip(four.as_chunks_mut::<4>().0.iter_mut()) {
                pixel.copy_from_slice(&dithered(colour, x, y).to_le_bytes());
            }
            let (parts, rest) = pixels.as_chunks_mut::<16>();
            for part in parts {
                *part = four;
            }
            rest.copy_from_slice(&four[..rest.len()]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corners_are_rounded_and_smoothed() {
        let mut canvas = Canvas::new(20, 20);
        canvas.round(Rect::new(0, 0, 20, 20), 8.0, 0x00FF_FFFF, 255);
        assert_eq!(canvas.colour_at(0, 0), 0);
        assert_eq!(canvas.colour_at(10, 10), 0x00FF_FFFF);
        let edge = canvas.colour_at(2, 2) & 0xFF;
        assert!(edge > 0 && edge < 255, "{edge}");
    }

    #[test]
    fn an_iris_opens_from_its_centre() {
        let mut canvas = Canvas::new(40, 40);
        canvas.iris((20, 20), 10.0, 4.0, 0x0000_00FF, 0x00FF_0000);
        assert_eq!(canvas.pixels()[..4], [255, 0, 0, 255]);
        let middle = (20 * 40 + 20) * 4;
        assert_eq!(canvas.pixels()[middle..middle + 4], [0; 4]);
    }

    #[test]
    fn black_is_keyed_out() {
        let mut canvas = Canvas::new(2, 1);
        canvas.fill(Rect::new(0, 0, 1, 1), 0x0080_4000);
        canvas.key_out(255);
        assert_eq!(canvas.pixels(), [0, 127, 255, 128, 0, 0, 0, 0]);
    }

    #[test]
    fn a_comet_is_brightest_at_its_head() {
        let mut canvas = Canvas::new(40, 40);
        canvas.comet((20, 20), 15.0, 2.0, 0.25, 0.5, 0x00FF_FFFF);
        let (head, tail) = (canvas.colour_at(20, 35), canvas.colour_at(35, 19));
        assert!(head > tail, "{head:x} {tail:x}");
        assert_eq!(canvas.colour_at(20, 4), 0);
    }

    #[test]
    fn a_veil_leaves_only_the_card_opaque() {
        let mut canvas = Canvas::new(20, 20);
        canvas.fill(Rect::new(0, 0, 20, 20), 0x00FF_FFFF);
        canvas.veil(Rect::new(5, 5, 10, 10), 2.0, 128);
        assert_eq!(canvas.pixels()[..4], [0, 0, 0, 128]);
        let middle = (10 * 20 + 10) * 4;
        assert_eq!(canvas.pixels()[middle..middle + 4], [255; 4]);
    }

    #[test]
    fn overlapping_segments_blend_an_edge_once() {
        let draw = |times| {
            let mut canvas = Canvas::new(30, 30);
            let mut ink = Ink::new(30, 30);
            for _ in 0..times {
                canvas.line(&mut ink, (5, 5), (24, 17), 4, 0x00FF_FFFF);
            }
            canvas.pixels().to_vec()
        };
        assert_eq!(draw(1), draw(5));
        assert!(draw(1).iter().any(|&b| b > 0 && b < 255));
    }

    #[test]
    fn effects_are_clipped_at_the_edges() {
        let mut canvas = Canvas::new(8, 8);
        canvas.gradient(0x0010_1010, 0x0020_2020);
        canvas.glow((-2, 20), 30, 0x00FF_0000, 200);
        canvas.shadow(Rect::new(4, 4, 8, 8), 4.0, 6, 100);
        canvas.circle(0, 0, 5, 0x00FF_FFFF);
    }
}
