//! Which slot holds what, and what flashing, booting and rollback change.

use serde::{Deserialize, Serialize};

/// Boots a new system is given to succeed.
const ATTEMPTS: u32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Slot {
    A,
    B,
}

impl Slot {
    pub fn other(self) -> Self {
        match self {
            Self::A => Self::B,
            Self::B => Self::A,
        }
    }

    pub fn directory(self) -> &'static str {
        match self {
            Self::A => "a",
            Self::B => "b",
        }
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct State {
    /// The key of the first ROM flashed, as hex. Others are refused.
    pub developer: Option<String>,
    /// The system that last booted successfully.
    pub active: Option<Slot>,
    /// A system flashed and not yet proved.
    pub pending: Option<Slot>,
    /// The system before the active one, while it is still there to go back to.
    pub previous: Option<Slot>,
    /// Boots of the pending system so far.
    #[serde(default)]
    pub attempts: u32,
    /// The version in each slot.
    pub a: Option<String>,
    pub b: Option<String>,
}

impl State {
    pub fn version(&self, slot: Slot) -> Option<&str> {
        match slot {
            Slot::A => self.a.as_deref(),
            Slot::B => self.b.as_deref(),
        }
    }

    fn set_version(&mut self, slot: Slot, version: Option<String>) {
        match slot {
            Slot::A => self.a = version,
            Slot::B => self.b = version,
        }
    }

    /// Where the next ROM goes: never over the active system.
    pub fn target(&self) -> Slot {
        self.active.map_or(Slot::A, Slot::other)
    }

    /// Forgets what is in the target slot, to be saved before the slot is written over.
    pub fn clear_target(&mut self) {
        let slot = self.target();
        self.pending = None;
        self.attempts = 0;
        if self.previous == Some(slot) {
            self.previous = None;
        }
        self.set_version(slot, None);
    }

    /// The target slot has been written.
    pub fn flashed(&mut self, version: String) {
        let slot = self.target();
        self.set_version(slot, Some(version));
        self.pending = Some(slot);
    }

    /// Drops a pending system that has used up its boots. Says which.
    pub fn give_up(&mut self) -> Option<Slot> {
        if self.attempts < ATTEMPTS {
            return None;
        }
        self.attempts = 0;
        self.pending.take()
    }

    /// The system to boot now.
    pub fn next(&self) -> Option<Slot> {
        self.pending.or(self.active)
    }

    /// The pending system has booted successfully.
    pub fn succeeded(&mut self) {
        if let Some(slot) = self.pending.take() {
            self.previous = self.active;
            self.active = Some(slot);
            self.attempts = 0;
        }
    }

    /// Goes back: drops a pending system, or else returns to the one before the active one.
    pub fn roll_back(&mut self) -> bool {
        if self.pending.take().is_some() {
            self.attempts = 0;
        } else if let Some(slot) = self.previous {
            self.previous = self.active;
            self.active = Some(slot);
        } else {
            return false;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flash(state: &mut State, version: &str) {
        state.clear_target();
        state.flashed(version.into());
    }

    #[test]
    fn a_new_system_is_kept_only_after_it_succeeds() {
        let mut state = State::default();
        flash(&mut state, "1");
        assert_eq!((state.next(), state.active), (Some(Slot::A), None));
        state.succeeded();
        flash(&mut state, "2");
        assert_eq!((state.next(), state.active), (Some(Slot::B), Some(Slot::A)));
        state.succeeded();
        assert_eq!(
            (state.active, state.previous),
            (Some(Slot::B), Some(Slot::A))
        );

        assert!(state.roll_back());
        assert_eq!(state.version(state.next().unwrap()), Some("1"));
        // And forward again.
        assert!(state.roll_back());
        assert_eq!(state.version(state.next().unwrap()), Some("2"));
    }

    #[test]
    fn a_system_that_keeps_failing_is_dropped() {
        let mut state = State::default();
        flash(&mut state, "1");
        state.succeeded();
        flash(&mut state, "2");
        state.attempts = 1;
        assert_eq!(state.give_up(), None);
        state.attempts = 2;
        assert_eq!(state.give_up(), Some(Slot::B));
        assert_eq!((state.next(), state.attempts), (Some(Slot::A), 0));
        assert!(!state.roll_back());
    }

    #[test]
    fn flashing_replaces_what_is_not_running() {
        let mut state = State::default();
        flash(&mut state, "1");
        flash(&mut state, "2");
        assert_eq!(
            (state.pending, state.version(Slot::B)),
            (Some(Slot::A), None)
        );
        state.succeeded();
        flash(&mut state, "3");
        state.succeeded();
        // The next flash takes the slot of the system there was to go back to.
        flash(&mut state, "4");
        assert_eq!((state.previous, state.version(Slot::A)), (None, Some("4")));
    }
}
