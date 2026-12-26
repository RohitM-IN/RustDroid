//! State and error mapping of the hardware services.

use rd_interfaces::input::{KeyEvent, Pointer};
use rd_ipc_core::CallError;
use std::collections::VecDeque;
use std::io;

const KEPT: usize = 256;
/// Small enough that a full reply fits in one frame.
pub const KEYS_PER_REPLY: usize = 64;

pub fn hardware_error(error: io::Error) -> CallError {
    CallError::Failed(error.to_string())
}

/// The most recent key events, numbered from 1, and the latest pointer position.
#[derive(Default)]
pub struct InputLog {
    pointer: Option<Pointer>,
    recent: VecDeque<KeyEvent>,
    last: u64,
}

impl InputLog {
    pub fn move_pointer(&mut self, x: u16, y: u16) {
        let sequence = self.pointer.map_or(0, |p| p.sequence) + 1;
        self.pointer = Some(Pointer { sequence, x, y });
    }

    /// The pointer, if it has moved since `after`.
    pub fn pointer_after(&self, after: u64) -> Option<Pointer> {
        self.pointer.filter(|p| p.sequence > after)
    }

    pub fn push(&mut self, device: &str, code: u16, value: i32) {
        if self.recent.len() == KEPT {
            self.recent.pop_front();
        }
        self.last += 1;
        self.recent.push_back(KeyEvent {
            sequence: self.last,
            device: device.chars().take(64).collect(),
            code,
            value,
            pointer: self.pointer.map(|p| (p.x, p.y)),
        });
    }

    pub fn since(&self, after: u64) -> Vec<KeyEvent> {
        self.recent
            .iter()
            .filter(|e| e.sequence > after)
            .take(KEYS_PER_REPLY)
            .cloned()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_paged_and_bounded() {
        let mut log = InputLog::default();
        for code in 0..300 {
            log.push("kbd", code, 1);
        }
        let page = log.since(0);
        assert_eq!(page.len(), KEYS_PER_REPLY);
        assert_eq!(page[0].sequence, 45);
        assert!(log.since(300).is_empty());
    }

    #[test]
    fn clicks_carry_the_latest_position() {
        let mut log = InputLog::default();
        assert_eq!(log.pointer_after(0), None);
        log.move_pointer(1, 2);
        log.push("tablet", 272, 1);
        assert_eq!(log.since(0)[0].pointer, Some((1, 2)));
        assert_eq!(log.pointer_after(0).map(|p| p.sequence), Some(1));
        assert_eq!(log.pointer_after(1), None);
    }
}
