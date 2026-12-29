//! The gallery: all the drawings, to scroll through and choose from.

use super::Page;
use crate::sketch::{Stroke, decode, export, most_scroll, new, thumbnail};
use rd_interfaces::window::Event;

/// The gallery while it is showing.
pub(super) struct Gallery {
    numbers: Vec<u32>,
    pub(super) drawings: Vec<Vec<Stroke>>,
    pub(super) scroll: u32,
    /// Where the finger landed and was last, and whether it has become a drag.
    finger: Option<(i32, i32, bool)>,
}

impl Page<'_> {
    pub(super) fn open_gallery(&mut self) {
        let numbers = self.book.numbers();
        let drawings = numbers
            .iter()
            .map(|&n| decode(&self.book.read(n)))
            .collect();
        println!("[SKETCH] gallery: {}", numbers.len());
        self.gallery = Some(Gallery {
            numbers,
            drawings,
            scroll: 0,
            finger: None,
        });
    }

    /// Scrolls the gallery, or chooses in it. Says whether the picture changed.
    pub(super) fn browse(&mut self, event: Event) -> bool {
        let Some(gallery) = &mut self.gallery else {
            return false;
        };
        match event {
            Event::Button {
                y, pressed: true, ..
            } => gallery.finger = Some((y, y, false)),
            Event::Motion { y, .. } => {
                let Some((from, last, dragging)) = &mut gallery.finger else {
                    return false;
                };
                *dragging |= (y - *from).abs() > rd_sdk::sized(16) as i32;
                if *dragging {
                    let to = i64::from(gallery.scroll) + i64::from(*last - y);
                    let most = i64::from(most_scroll(gallery.numbers.len()));
                    gallery.scroll = to.clamp(0, most) as u32;
                    *last = y;
                    self.redraw();
                    return true;
                }
            }
            Event::Button {
                x,
                y,
                pressed: false,
                ..
            } => {
                let Some((.., false)) = gallery.finger.take() else {
                    return false;
                };
                let chosen = (0..gallery.numbers.len())
                    .find(|&i| thumbnail(i, gallery.scroll).is_some_and(|a| a.contains(x, y)));
                if export().contains(x, y) && gallery.scroll == 0 {
                    self.book.export();
                    return false;
                } else if new().contains(x, y) {
                    self.book.another();
                } else if let Some(at) = chosen {
                    let number = gallery.numbers[at];
                    self.book.take(number);
                } else {
                    return false;
                }
                self.gallery = None;
                self.strokes_changed();
                self.redraw();
                return true;
            }
            _ => {}
        }
        false
    }
}
