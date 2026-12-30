//! One picture to zoom with two fingers and to move.

use crate::msg::Msg;
use crate::state::Gallery;
use rd_sdk::design::{Gesture, Page};

impl Gallery {
    pub(crate) fn viewer(&self) -> Page<Msg> {
        Page::new("Viewer").back(Msg::Leave).viewer(
            Some(self.photo.0.clone()),
            self.zoom.max(100),
            self.moved,
            Msg::Gesture,
        )
    }

    pub(crate) fn gesture(&mut self, gesture: Gesture) {
        match gesture {
            Gesture::Pinch(by, ..) => {
                self.zoom = ((self.zoom.max(100) as f32 * by) as u32).clamp(100, 800);
            }
            Gesture::Pan(across, down) => {
                self.moved = (self.moved.0 + across, self.moved.1 + down);
            }
            Gesture::Swipe(_) => (self.zoom, self.moved) = (100, (0, 0)),
        }
    }
}
