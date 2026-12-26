//! How a list keeps moving after a finger lets go of it.

/// Time for the speed to fall to about a third.
const SLOWING: f32 = 0.33;
/// Pixels a second below which the list has stopped.
const STILL: f32 = 40.0;
const FASTEST: f32 = 6000.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fling {
    position: f32,
    velocity: f32,
}

impl Fling {
    /// `None` if the finger was too slow to set it going.
    pub fn start(position: u32, velocity: f32) -> Option<Self> {
        (velocity.abs() > STILL * 3.0).then(|| Self {
            position: position as f32,
            velocity: velocity.clamp(-FASTEST, FASTEST),
        })
    }

    /// Moves on by `seconds`, in a list that scrolls as far as `most`. Returns where it is,
    /// and whether it is still moving.
    pub fn step(&mut self, seconds: f32, most: u32) -> (u32, bool) {
        self.position += self.velocity * seconds;
        self.velocity *= (-seconds / SLOWING).exp();
        let inside = self.position.clamp(0.0, most as f32);
        let moving = inside == self.position && self.velocity.abs() > STILL;
        (inside.round() as u32, moving)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fling_slows_down_and_stops_at_the_end() {
        let mut fling = Fling::start(0, 2000.0).unwrap();
        let mut at = (0, true);
        for _ in 0..300 {
            at = fling.step(0.016, 10_000);
        }
        assert!(!at.1);
        assert!((500..800).contains(&at.0), "{}", at.0);

        let mut fling = Fling::start(90, 5000.0).unwrap();
        assert_eq!(fling.step(0.1, 100), (100, false));
        assert_eq!(Fling::start(0, 10.0), None);
    }
}
