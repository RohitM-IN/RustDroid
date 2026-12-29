//! Where the card and its buttons are. The screen test taps these.

use rd_ui::{Rect, rect};

pub fn card() -> Rect {
    rect(36, 690, 648, 560)
}
pub fn always() -> Rect {
    rect(68, 894, 584, 88)
}
pub fn once() -> Rect {
    rect(68, 998, 584, 88)
}
pub fn deny() -> Rect {
    rect(68, 1102, 584, 88)
}
