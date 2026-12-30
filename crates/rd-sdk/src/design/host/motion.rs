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
    /// The side panel is wanted out, and how many pictures of its way there it has made.
    open: bool,
    drawn: u32,
    /// How many pictures the ripple under a finger has spread, while one is down.
    ripple: Option<u32>,
    /// How far the page is stretched past an end, in pixels down, and whether a finger still
    /// holds it there.
    stretch: i32,
    stretching: bool,
}

/// How many pictures a ripple takes to cover what is pressed.
const RIPPLE: u32 = 12;

/// How many pictures the side panel takes to come or go.
const SLIDE: u32 = 10;

impl Motion {
    pub(super) fn enter(&mut self) {
        self.left = FRAMES;
    }

    pub(super) fn open(&mut self, open: bool) {
        self.open = open;
    }

    /// Brings the side panel out the rest of the way from where a finger left it, `slid` out
    /// of 1000.
    pub(super) fn open_from(&mut self, slid: u32) {
        self.open = true;
        while self.drawn < SLIDE && self.panel() < slid {
            self.drawn += 1;
        }
    }

    pub(super) fn is_open(&self) -> bool {
        self.open
    }

    /// A finger came down, or lifted.
    pub(super) fn press(&mut self, down: bool) {
        self.ripple = down.then_some(0);
        self.stretching &= down;
    }

    /// How far the ripple has spread, out of 1000.
    pub(super) fn ripple(&self) -> u32 {
        self.ripple.map_or(0, |drawn| drawn * 1000 / RIPPLE)
    }

    /// Pulls the page `by` pixels further past its end, no further than `most`.
    pub(super) fn pull_past(&mut self, by: i32, most: i32) {
        self.stretch = (self.stretch + by).clamp(-most, most);
        self.stretching = true;
    }

    pub(super) fn stretch(&self) -> i32 {
        self.stretch
    }

    /// How much of the side panel is out, out of 1000: quickly at first, then slowing.
    pub(super) fn panel(&self) -> u32 {
        let to_go = SLIDE - self.drawn;
        1000 - 1000 * to_go * to_go / (SLIDE * SLIDE)
    }

    fn sliding(&self) -> bool {
        self.drawn != if self.open { SLIDE } else { 0 }
    }

    pub(super) fn step(&mut self, spinning: bool) {
        self.left = self.left.saturating_sub(1);
        self.ripple = self.ripple.map(|drawn| (drawn + 1).min(RIPPLE));
        // Let go, it springs back.
        if !self.stretching {
            self.stretch = self.stretch * 2 / 3;
        }
        if self.sliding() {
            self.drawn = if self.open {
                self.drawn + 1
            } else {
                self.drawn - 1
            };
        }
        if spinning {
            self.turn = self.turn.wrapping_add(1) % 8;
        }
    }

    /// How often a picture is wanted, if anything moves.
    pub(super) fn every(&self, spinning: bool) -> Option<Duration> {
        let spreading = self.ripple.is_some_and(|drawn| drawn < RIPPLE);
        let springing = !self.stretching && self.stretch != 0;
        if self.left > 0 || self.sliding() || spreading || springing {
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
    fn the_side_panel_comes_all_the_way_out_and_goes_back() {
        let mut motion = Motion::default();
        for (open, end) in [(true, 1000), (false, 0)] {
            motion.open(open);
            while motion.every(false).is_some() {
                motion.step(false);
            }
            assert_eq!(motion.panel(), end);
        }
    }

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
