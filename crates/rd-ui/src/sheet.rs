//! A sheet pulled down from the top: it follows the finger, and when let go carries on the way
//! it was going and settles.

use std::time::Instant;

/// Pixels a second that count as a flick, which decides the way whatever the distance.
const FLICK: f32 = 500.0;
/// The share of the way left that is covered is larger the higher this is.
const SNAP: f32 = 16.0;

pub struct Sheet {
    height: f32,
    /// How much of it shows, in pixels.
    shown: f32,
    /// How much showed when the finger took hold.
    held: f32,
    /// Where the finger was, and when.
    finger: Option<(i32, Instant)>,
    speed: f32,
    /// Where it is settling.
    target: Option<f32>,
    /// Where it was last reported.
    at: i32,
    stepped: Instant,
}

impl Sheet {
    pub fn new(height: f32) -> Self {
        Self {
            height,
            shown: 0.0,
            held: 0.0,
            finger: None,
            speed: 0.0,
            target: None,
            at: 0,
            stepped: Instant::now(),
        }
    }

    /// One that starts out showing all of itself.
    pub fn covering(height: f32) -> Self {
        Self {
            shown: height,
            at: height as i32,
            ..Self::new(height)
        }
    }

    pub fn hold(&mut self, y: i32) {
        self.finger = Some((y, Instant::now()));
        (self.speed, self.target) = (0.0, None);
        self.held = self.shown;
    }

    pub fn drag(&mut self, y: i32) {
        let Some((last, seen)) = &mut self.finger else {
            return;
        };
        let now = Instant::now();
        let moved = (y - *last) as f32;
        let seconds = (now - *seen).as_secs_f32().max(0.004);
        self.speed = self.speed * 0.4 + moved / seconds * 0.6;
        self.shown = (self.shown + moved).clamp(0.0, self.height);
        (*last, *seen) = (y, now);
    }

    pub fn release(&mut self) {
        if let Some((_, seen)) = self.finger.take() {
            let flicked = seen.elapsed().as_secs_f32() < 0.08 && self.speed.abs() > FLICK;
            let open = if flicked {
                self.speed > 0.0
            } else {
                // A quarter of the way is enough, whichever way it was taken.
                let enough = self.height / 4.0;
                if self.held > self.height / 2.0 {
                    self.shown > self.height - enough
                } else {
                    self.shown > enough
                }
            };
            self.settle(open);
        }
    }

    pub fn settle(&mut self, open: bool) {
        self.finger = None;
        self.target = Some(if open { self.height } else { 0.0 });
        self.stepped = Instant::now();
    }

    pub fn moving(&self) -> bool {
        self.finger.is_some() || self.target.is_some()
    }

    /// Moves on, and returns how much shows if that has changed or it has just arrived.
    pub fn step(&mut self) -> Option<i32> {
        let now = Instant::now();
        let seconds = now.duration_since(self.stepped).as_secs_f32();
        self.stepped = now;
        let mut arrived = false;
        if let Some(target) = self.target {
            self.shown += (target - self.shown) * (1.0 - (-SNAP * seconds).exp());
            if (target - self.shown).abs() < 2.0 {
                (self.shown, self.target, arrived) = (target, None, true);
            }
        }
        let at = self.shown.round() as i32;
        let changed = at != self.at || arrived;
        self.at = at;
        changed.then_some(at)
    }

    /// Whether it has come to rest, open or closed.
    pub fn arrived(&self) -> bool {
        !self.moving()
    }

    /// Closed, and going nowhere.
    pub fn gone(&self) -> bool {
        !self.moving() && self.shown == 0.0
    }
}
