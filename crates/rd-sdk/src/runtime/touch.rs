//! What fingers do: taps, drags, flicks, holds and pinches.

use super::Session;
use crate::App;
use rd_interfaces::window::Phase;
use rd_ui::scroll::Fling;
use std::time::{Duration, Instant};

/// A finger that moves further than this drags, and does not tap.
const SLOP: i32 = 16;
/// How long a finger rests before it is holding.
const HOLD: Duration = Duration::from_millis(500);
/// A finger that rested this long before lifting does not fling.
const RESTED: Duration = Duration::from_millis(80);
/// Where a fling counts from, so that it can go either way without reaching an end.
const MIDWAY: u32 = 1 << 20;

/// A finger on the screen that has not yet become a tap or a swipe.
#[derive(Clone, Copy)]
pub(super) struct Finger {
    /// Where it landed.
    pub(super) from: (i32, i32),
    /// Where it was last seen.
    pub(super) last: (i32, i32),
    pub(super) dragging: bool,
    /// Since when, until it has rested long enough to count as holding.
    pub(super) resting: Option<Instant>,
    /// When it last moved, and how fast down the screen it was going.
    pub(super) seen: Instant,
    pub(super) speed: f32,
}

/// A drag that goes on by itself after the finger has left.
#[derive(Clone, Copy)]
pub(super) struct Momentum {
    pub(super) fling: Fling,
    pub(super) at: u32,
    pub(super) stepped: Instant,
}

/// A further finger on the screen.
#[derive(Clone, Copy)]
pub(super) struct Second {
    pub(super) id: u8,
    pub(super) from: (i32, i32),
    pub(super) at: (i32, i32),
    /// The two are moving a picture, rather than tapping each for itself.
    pub(super) pinching: bool,
}

/// How far apart two fingers are, and the point half way between them.
pub(super) fn spread(a: (i32, i32), b: (i32, i32)) -> (f32, (i32, i32)) {
    let apart = ((a.0 - b.0) as f32).hypot((a.1 - b.1) as f32);
    // Fingers nearly on top of each other would make any movement a huge zoom.
    (apart.max(48.0), ((a.0 + b.0) / 2, (a.1 + b.1) / 2))
}

impl<A: App> Session<'_, A> {
    /// The two fingers are now here.
    pub(super) fn pinched(&mut self, first: (i32, i32), second: (i32, i32)) {
        let Some(before) = self.second else { return };
        let (was, from) = spread(self.first, before.at);
        let (now, to) = spread(first, second);
        self.app.pinch(now / was, to.0, to.1);
        self.app.drag_across(to.0 - from.0);
        self.app.drag(to.1 - from.1);
    }

    /// A finger other than the first. It types on the keyboard, pinches where the application
    /// takes that, and otherwise taps. `true` if the picture changed.
    pub(super) fn other(&mut self, id: u8, at: (i32, i32), phase: Phase) -> bool {
        let ours = self.second.filter(|s| s.id == id);
        match phase {
            Phase::Down if self.second.is_none() => {
                let pinching = self.app.pinches();
                if pinching {
                    // What the first finger was doing is over.
                    if std::mem::take(&mut self.grabbed) {
                        self.app
                            .release(self.first.0, self.first.1, &mut self.device);
                    }
                    self.finger = None;
                }
                self.second = Some(Second {
                    id,
                    from: at,
                    at,
                    pinching,
                });
                return true;
            }
            Phase::Move => {
                if let Some(second) = ours {
                    if second.pinching {
                        self.pinched(self.first, at);
                    }
                    self.second = Some(Second { at, ..second });
                }
            }
            Phase::Up => {
                if let Some(second) = ours {
                    self.second = None;
                    let (dx, dy) = (at.0 - second.from.0, at.1 - second.from.1);
                    let still = dx.abs() <= SLOP && dy.abs() <= SLOP;
                    if !second.pinching && still {
                        self.app.tap(at.0, at.1, &mut self.device);
                    }
                }
            }
            Phase::Down => {}
        }
        false
    }

    pub(super) fn landed(&mut self, x: i32, y: i32) -> bool {
        if self.app.grab(x, y) {
            self.grabbed = true;
        } else {
            // A finger on what is still moving stops it, and is no tap.
            let stopped = self.momentum.take().is_some();
            self.finger = Some(Finger {
                from: (x, y),
                last: (x, y),
                dragging: stopped,
                resting: (!stopped).then(Instant::now),
                seen: Instant::now(),
                speed: 0.0,
            });
        }
        false
    }

    pub(super) fn moved(&mut self, x: i32, y: i32) {
        if self.grabbed {
            self.app.slide(x, y, &mut self.device);
        }
        let Some(finger) = &mut self.finger else {
            return;
        };
        let (from, last) = (finger.from, finger.last);
        finger.dragging |= (y - from.1).abs() > SLOP || (x - from.0).abs() > SLOP * 4;
        if finger.dragging {
            finger.resting = None;
            finger.last = (x, y);
            let now = Instant::now();
            let seconds = (now - finger.seen).as_secs_f32().max(0.004);
            // Smoothed, single readings jump about.
            finger.speed = finger.speed * 0.4 + (y - last.1) as f32 / seconds * 0.6;
            finger.seen = now;
            self.app.drag_across(x - last.0);
            self.app.drag(y - last.1);
        }
    }

    pub(super) fn lifted(&mut self, x: i32, y: i32) -> bool {
        if std::mem::take(&mut self.grabbed) {
            self.app.release(x, y, &mut self.device);
        } else if let Some(finger) = self.finger.take() {
            if finger.dragging {
                if finger.seen.elapsed() < RESTED {
                    let fling = Fling::start(MIDWAY, finger.speed);
                    self.momentum = fling.map(|fling| Momentum {
                        fling,
                        at: MIDWAY,
                        stepped: Instant::now(),
                    });
                }
                self.app.swiped(x - finger.from.0, y - finger.from.1);
            } else {
                self.app.tap(x, y, &mut self.device);
            }
        }
        false
    }

    /// What time alone brings about: a finger held still, and a key held down. `true` if the
    /// application took the hold.
    pub(super) fn wait_out(&mut self) -> bool {
        if let Some(momentum) = &mut self.momentum {
            let now = Instant::now();
            let seconds = now.duration_since(momentum.stepped).as_secs_f32();
            let (at, moving) = momentum.fling.step(seconds, MIDWAY * 2);
            self.app.drag(at as i32 - momentum.at as i32);
            (momentum.at, momentum.stepped) = (at, now);
            if !moving || !self.visible {
                self.momentum = None;
            }
        }
        let mut held = false;
        if let Some(finger) = &mut self.finger
            && finger.resting.is_some_and(|since| since.elapsed() >= HOLD)
        {
            finger.resting = None;
            let (x, y) = finger.from;
            held = self.app.hold(x, y, &mut self.device);
            if held {
                self.finger = None;
            }
        }
        held
    }
}
