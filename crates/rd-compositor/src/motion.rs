//! How windows move: applications grow into place as they open and shrink away as they close,
//! and the system can slide a surface of its own, as the panel follows a finger.

use crate::stacking::application;
use crate::{Manager, Owner};
use rd_hal::Effect;
use rd_interfaces::window::Placement;
use rd_ipc_core::CallError;

/// Seconds an application takes to open, and to close, which is quicker to get out of the way.
const OPENING: f32 = 0.28;
const CLOSING: f32 = 0.22;
/// The size a window starts from or ends at, in thousandths.
const SMALL: f32 = 860.0;

/// The size, in thousandths, of a window that is no bigger than an icon.
const ICON: f32 = 160.0;

/// Where a window is drawn: its size about its centre, and how far that is moved.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Pose {
    scale: f32,
    right: f32,
    down: f32,
}

const IN_PLACE: Pose = Pose {
    scale: 1000.0,
    right: 0.0,
    down: 0.0,
};

impl Pose {
    pub fn effect(self, opacity: u8) -> Effect {
        Effect {
            opacity,
            scale: self.scale as u16,
            right: self.right as i32,
            down: self.down as i32,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Transition {
    pub surface: u32,
    pub closing: bool,
    spent: f32,
    /// What it grows from, or shrinks to.
    shrunk: Pose,
    /// Where it stands, or is let go from.
    full: Pose,
}

impl Transition {
    fn length(&self) -> f32 {
        if self.closing { CLOSING } else { OPENING }
    }

    /// Fast at first, settling at the end.
    pub fn effect(&self) -> Effect {
        let t = (self.spent / self.length()).clamp(0.0, 1.0);
        let eased = 1.0 - (1.0 - t).powi(3);
        let there = if self.closing { 1.0 - eased } else { eased };
        let between = |from: f32, to: f32| from + (to - from) * there;
        let pose = Pose {
            scale: between(self.shrunk.scale, self.full.scale),
            right: between(self.shrunk.right, self.full.right),
            down: between(self.shrunk.down, self.full.down),
        };
        // Solid well before it has arrived, or what is beneath muddles it.
        pose.effect((there * 1.6 * 255.0).min(255.0) as u8)
    }
}

impl Manager {
    /// Animates applications coming and going.
    pub fn with_transitions(mut self) -> Self {
        self.animated = true;
        self
    }

    pub(crate) fn transition(&mut self, surface: u32, closing: bool) {
        let Some(found) = self.surfaces.iter().find(|s| s.id == surface) else {
            return;
        };
        let (uid, at, drawn) = (found.owner.uid, found.at, found.pixels.is_some());
        if !self.animated || !application(uid) || !drawn {
            return;
        }
        // From the icon it was opened by, if it was one on the home screen.
        let shrunk = self.origins.get(&uid).map_or(
            Pose {
                scale: SMALL,
                ..IN_PLACE
            },
            |&(x, y)| Pose {
                scale: ICON,
                right: x as f32 - (at.x + at.width / 2) as f32,
                down: y as f32 - (at.y + at.height / 2) as f32,
            },
        );
        let full = if closing { self.lift_pose() } else { None };
        self.transitions.retain(|t| t.surface != surface);
        self.transitions.push(Transition {
            surface,
            closing,
            spent: 0.0,
            shrunk,
            full: full.unwrap_or(IN_PLACE),
        });
    }

    /// Where a finger swiping up to go home has the application on screen.
    pub(crate) fn lifted(&self, uid: u32) -> Option<Pose> {
        let moved = self.foreground == Some(uid) && application(uid);
        self.lift_pose().filter(|_| moved)
    }

    /// How a finger that has come this far draws it.
    fn lift_pose(&self) -> Option<Pose> {
        if self.lift == 0 {
            return None;
        }
        let shrunk = (self.lift * 600 / self.screen.1.max(1)).min(500);
        Some(Pose {
            scale: (1000 - shrunk) as f32,
            right: 0.0,
            down: -((self.lift / 2) as f32),
        })
    }

    /// Lifts the application on screen `by` pixels, or puts it back.
    pub fn lift(&mut self, by: u32) -> bool {
        let by = by.min(self.screen.1);
        if by == self.lift || self.foreground.is_none() {
            return false;
        }
        self.lift = by;
        self.damage_all();
        true
    }

    pub fn animating(&self) -> bool {
        !self.transitions.is_empty()
    }

    /// Moves on what is in motion by `seconds`.
    pub fn step(&mut self, seconds: f32) {
        if !self.animating() {
            return;
        }
        for transition in &mut self.transitions {
            transition.spent += seconds;
        }
        self.transitions.retain(|t| t.spent < t.length());
        self.damage_all();
    }

    fn damage_all(&mut self) {
        let (width, height) = self.screen;
        self.damage = vec![Placement {
            x: 0,
            y: 0,
            width,
            height,
        }];
    }

    /// Draws a surface `down` pixels below its place, or above if negative.
    pub fn shift(&mut self, owner: Owner, id: u32, down: i32) -> Result<(), CallError> {
        self.owned(owner, id)?.shift = down;
        self.damage_all();
        Ok(())
    }
}
