//! The wheels a time is chosen on: the timer's hours, minutes and seconds, and an alarm's hour
//! and minute.

/// How far a finger travels for one step, in pixels.
const STEP: i32 = 56;

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Wheel {
    pub(super) value: u32,
    /// One more than the highest value.
    pub(super) size: u32,
    /// What a finger has moved that is not a whole step yet.
    travel: i32,
}

impl Wheel {
    pub(super) fn new(value: u32, size: u32) -> Self {
        Self {
            value: value % size,
            size,
            travel: 0,
        }
    }

    /// The value `steps` away, going round.
    pub(super) fn away(&self, steps: i32) -> u32 {
        (i64::from(self.value) + i64::from(steps)).rem_euclid(i64::from(self.size)) as u32
    }

    pub(super) fn step(&mut self, steps: i32) {
        self.value = self.away(steps);
    }

    /// A finger moved `dy` pixels down, which brings earlier values round.
    pub(super) fn roll(&mut self, dy: i32) {
        self.travel -= dy;
        self.step(self.travel / STEP);
        self.travel %= STEP;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wheel_goes_round_and_keeps_part_steps() {
        let mut wheel = Wheel::new(0, 60);
        wheel.step(-1);
        assert_eq!(wheel.value, 59);
        wheel.roll(-30);
        assert_eq!(wheel.value, 59);
        wheel.roll(-30);
        assert_eq!(wheel.value, 0);
    }
}
