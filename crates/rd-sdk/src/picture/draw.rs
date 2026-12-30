//! Putting a picture on the screen.

use super::Picture;
use rd_ui::{Canvas, Rect};

impl Picture {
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
