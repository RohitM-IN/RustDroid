//! What moves by itself: a page coming in, and a spinner going round.

use std::time::Duration;

/// Between the pictures of a page coming in.
const FRAME: Duration = Duration::from_millis(16);
/// Between the steps of a spinner.
const STEP: Duration = Duration::from_millis(100);
/// How many pictures a page takes to come in.
const FRAMES: u32 = 12;

#[derive(Clone, Copy, PartialEq, Default)]
pub(super) struct Motion {
    /// Pictures still to come of the page coming in.
    left: u32,
    /// How far the spinner has turned.
    pub(super) turn: u32,
}

impl Motion {
    pub(super) fn enter(&mut self) {
        self.left = FRAMES;
    }

    pub(super) fn step(&mut self, spinning: bool) {
        self.left = self.left.saturating_sub(1);
        if spinning {
            self.turn = self.turn.wrapping_add(1) % 8;
        }
    }

    /// How often a picture is wanted, if anything moves.
    pub(super) fn every(&self, spinning: bool) -> Option<Duration> {
        if self.left > 0 {
            Some(FRAME)
        } else {
            spinning.then_some(STEP)
        }
    }

    /// How far to the right of its place the page is, on a screen `width` pixels across:
    /// quickly at first, then slowing into place.
    pub(super) fn offset(&self, width: u32) -> u32 {
        width / 5 * self.left.pow(2) / FRAMES.pow(2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_comes_to_rest() {
        let mut motion = Motion::default();
        motion.enter();
        assert_eq!(motion.offset(500), 100);
        for _ in 0..FRAMES {
            motion.step(false);
        }
        assert_eq!(motion.offset(500), 0);
        assert_eq!(motion.every(false), None);
    }
}
