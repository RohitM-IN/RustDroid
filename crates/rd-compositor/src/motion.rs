//! How windows move: applications grow into place as they open and shrink away as they close,
//! and the system can slide a surface of its own, as the panel follows a finger.

use crate::{Manager, Owner};
use rd_hal::Effect;
use rd_interfaces::ids;
use rd_interfaces::window::Placement;
use rd_ipc_core::CallError;

/// Seconds an application takes to open, and to close, which is quicker to get out of the way.
const OPENING: f32 = 0.28;
const CLOSING: f32 = 0.22;
/// The size a window starts from or ends at, in thousandths.
const SMALL: f32 = 860.0;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Transition {
    pub surface: u32,
    pub closing: bool,
    spent: f32,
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
        Effect {
            // Solid well before it has arrived, or what is beneath muddles it.
            opacity: (there * 1.6 * 255.0).min(255.0) as u8,
            scale: (SMALL + (1000.0 - SMALL) * there) as u16,
            down: 0,
        }
    }
}

impl Manager {
    /// Animates applications coming and going.
    pub fn with_transitions(mut self) -> Self {
        self.animated = true;
        self
    }

    pub(crate) fn transition(&mut self, surface: u32, closing: bool) {
        let found = self.surfaces.iter().find(|s| s.id == surface);
        let moves = found.is_some_and(|s| !ids::is_system(s.owner.uid) && s.pixels.is_some());
        if self.animated && moves {
            self.transitions.retain(|t| t.surface != surface);
            self.transitions.push(Transition {
                surface,
                closing,
                spent: 0.0,
            });
        }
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
