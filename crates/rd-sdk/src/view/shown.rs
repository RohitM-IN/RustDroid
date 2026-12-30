//! Drawing views and finding what a touch landed on.

use super::{Kind, ROOT, Tag, View, Views};
use crate::{Canvas, Fonts, Rect};

impl Views {
    /// Calls `seen` for each view shown, with where it is within `area`, those underneath
    /// first.
    fn walk(&self, area: Rect, seen: &mut dyn FnMut(Tag, &View, Rect)) {
        let mut left = vec![(ROOT, area.x, area.y)];
        while let Some((tag, x, y)) = left.pop() {
            let Some(view) = self.views.get(&tag) else {
                continue;
            };
            let at = if tag == ROOT {
                area
            } else {
                let frame = view.frame;
                Rect::new(x + frame.x, y + frame.y, frame.width, frame.height)
            };
            seen(tag, view, at);
            left.extend(view.children.iter().rev().map(|&tag| (tag, at.x, at.y)));
        }
    }

    /// The view on top at a point, of those within `area`.
    pub fn hit(&self, area: Rect, x: i32, y: i32) -> Option<Tag> {
        let mut top = None;
        self.walk(area, &mut |tag, _, at| {
            if at.contains(x, y) {
                top = Some(tag);
            }
        });
        top
    }

    /// Draws the views into `area`.
    pub fn draw(&self, canvas: &mut Canvas, fonts: &Fonts, area: Rect) {
        self.walk(area, &mut |_, view, at| match &view.kind {
            Kind::Box { colour, radius } => {
                if let Some(colour) = *colour {
                    canvas.round(at, *radius as f32, colour, 255);
                }
            }
            Kind::Text {
                text,
                size,
                colour,
                strong,
            } => {
                let font = if *strong {
                    &fonts.semibold
                } else {
                    &fonts.regular
                };
                let step = (size * 1.2) as u32;
                for (line, said) in (0u32..).zip(text.lines()) {
                    canvas.text(font, said, at.x, at.y + line * step, *size, *colour);
                }
            }
        });
    }
}
