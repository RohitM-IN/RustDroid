//! How much of the screen the application has, as the system says when the window is opened.

use crate::{HEIGHT, Rect, WIDTH};
use std::sync::atomic::{AtomicU32, Ordering};

static ACROSS: AtomicU32 = AtomicU32::new(WIDTH);
static DOWN: AtomicU32 = AtomicU32::new(HEIGHT);

/// The length to give the toolkit, or [`crate::sized`], to get `pixels`: for a length that was
/// measured rather than chosen.
pub fn unsized_length(pixels: u32) -> u32 {
    (pixels as f32 / rd_interfaces::device::sizedf(1.0)).round() as u32
}

/// The application's part of the screen. Lay out in this, not in fixed sizes.
pub fn area() -> Rect {
    let (across, down) = (&ACROSS, &DOWN);
    Rect::new(
        0,
        0,
        across.load(Ordering::Relaxed),
        down.load(Ordering::Relaxed),
    )
}

#[cfg(target_os = "linux")]
pub(crate) fn set(width: u32, height: u32) {
    ACROSS.store(width, Ordering::Relaxed);
    DOWN.store(height, Ordering::Relaxed);
}
