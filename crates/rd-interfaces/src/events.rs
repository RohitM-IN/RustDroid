//! The `events` interface.

use super::*;

pub const NAME: &str = "rustdroid.events";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    /// Increases by one with every event published, across all topics.
    pub sequence: u64,
    pub topic: String,
    /// UID of the publisher, as reported by the kernel.
    pub publisher: u32,
    pub payload: Vec<u8>,
}

methods!("rustdroid.events" version 3 {
    Publish = 0 ((String, Vec<u8>)) -> u64;
    // Events on a topic after a sequence number, oldest first, a few at a time.
    Since = 1 ((String, u64)) -> Vec<Event>;
});
