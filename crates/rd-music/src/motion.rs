//! Values that move from one number to another over a short time.

use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Tween {
    from: f32,
    to: f32,
    since: Option<Instant>,
    ms: u32,
}

impl Tween {
    /// At `value` and staying there.
    #[cfg(test)]
    pub fn still(value: f32) -> Self {
        Self {
            to: value,
            ..Self::default()
        }
    }

    fn progress(&self, now: Instant) -> f32 {
        let Some(since) = self.since else {
            return 1.0;
        };
        let passed = now.saturating_duration_since(since).as_secs_f32() * 1000.0;
        (passed / self.ms.max(1) as f32).min(1.0)
    }

    /// Where it is at `now`: quick to begin with, settling at the end.
    pub fn at(&self, now: Instant) -> f32 {
        let left = 1.0 - self.progress(now);
        self.to + (self.from - self.to) * left * left * left
    }

    pub fn moving(&self, now: Instant) -> bool {
        self.progress(now) < 1.0
    }

    pub fn target(&self) -> f32 {
        self.to
    }

    /// Sets off from where it is now.
    pub fn go(&mut self, to: f32, ms: u32, now: Instant) {
        *self = Self {
            from: self.at(now),
            to,
            since: Some(now),
            ms,
        };
    }

    /// Starts again at `from`.
    pub fn run(&mut self, from: f32, to: f32, ms: u32, now: Instant) {
        *self = Self {
            from,
            to,
            since: Some(now),
            ms,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn it_arrives_and_can_turn_back_from_anywhere() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut tween = Tween::still(0.0);
        assert!(!tween.moving(start));
        tween.go(1.0, 100, start);
        let half = tween.at(at(50));
        assert!(half > 0.5 && half < 1.0, "{half}");
        tween.go(0.0, 100, at(50));
        assert!((tween.at(at(50)) - half).abs() < 0.001);
        assert_eq!((tween.at(at(200)), tween.moving(at(200))), (0.0, false));
    }
}
