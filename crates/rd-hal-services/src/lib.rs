//! State and error mapping of the hardware services.

use rd_interfaces::input::KeyEvent;
use rd_ipc_core::CallError;
use std::collections::VecDeque;
use std::io;

const KEPT: usize = 256;
/// Small enough that a full reply fits in one frame.
pub const KEYS_PER_REPLY: usize = 64;

pub fn hardware_error(error: io::Error) -> CallError {
    CallError::Failed(error.to_string())
}

/// The most recent key events, numbered from 1.
#[derive(Default)]
pub struct KeyLog {
    recent: VecDeque<KeyEvent>,
    last: u64,
}

impl KeyLog {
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
        let mut log = KeyLog::default();
        for code in 0..300 {
            log.push("kbd", code, 1);
        }
        let page = log.since(0);
        assert_eq!(page.len(), KEYS_PER_REPLY);
        assert_eq!(page[0].sequence, 45);
        assert!(log.since(300).is_empty());
    }
}
