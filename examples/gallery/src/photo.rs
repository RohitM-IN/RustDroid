//! A picture made here, so that the gallery needs no file: a sun over two hills.

use rd_sdk::design::Image;
use rd_sdk::{Canvas, Picture, Rect};

#[derive(Clone, PartialEq)]
pub(crate) struct Photo(pub(crate) Image);

impl Default for Photo {
    fn default() -> Self {
        let area = Rect::new(0, 0, 320, 200);
        let mut canvas = Canvas::new(area.width, area.height);
        canvas.fill(area, 0x2B_2350);
        canvas.circle(230, 70, 34, 0xFF_8A5C);
        canvas.circle(80, 250, 130, 0x2F_9E6B);
        canvas.circle(260, 270, 140, 0x23_7A52);
        Self(Image::new(Picture::of(&canvas, area)))
    }
}
