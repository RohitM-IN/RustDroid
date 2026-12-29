//! The mark under a finger, showing that the touch was felt.

use rd_ui::Canvas;
use std::time::{Duration, Instant};

/// From touching to full size.
const GROW: Duration = Duration::from_millis(180);
/// From lifting to gone.
const FADE: Duration = Duration::from_millis(200);
const RADIUS: f32 = 56.0;
/// How strong it is out of 255.
const ALPHA: f32 = 40.0;

#[derive(Clone, Copy)]
pub(crate) struct Ripple {
    at: (i32, i32),
    since: Instant,
    lifted: Option<Instant>,
}

impl Ripple {
    pub(crate) fn new(x: i32, y: i32) -> Self {
        Self {
            at: (x, y),
            since: Instant::now(),
            lifted: None,
        }
    }

    pub(crate) fn lift(&mut self) {
        self.lifted.get_or_insert_with(Instant::now);
    }

    /// Whether the next picture differs from this one with nothing else happening.
    pub(crate) fn moving(&self) -> bool {
        self.lifted.is_some() || self.since.elapsed() < GROW
    }

    pub(crate) fn gone(&self) -> bool {
        self.lifted.is_some_and(|since| since.elapsed() >= FADE)
    }

    pub(crate) fn draw(&self, canvas: &mut Canvas, rgb: u32) {
        let grown = (self.since.elapsed().as_secs_f32() / GROW.as_secs_f32()).min(1.0);
        let left = self.lifted.map_or(1.0, |since| {
            1.0 - (since.elapsed().as_secs_f32() / FADE.as_secs_f32()).min(1.0)
        });
        // A ring as wide as its radius is a disc, and may hang off the edge of the screen.
        let half = rd_interfaces::device::sizedf(RADIUS) * (0.4 + 0.6 * grown) / 2.0;
        let centre = (self.at.0.max(0) as u32, self.at.1.max(0) as u32);
        canvas.ring(centre, half, half, rgb, (ALPHA * left) as u8);
    }
}
