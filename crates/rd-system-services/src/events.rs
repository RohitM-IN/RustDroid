//! The event service's: what was published lately.

use crate::{MAX_ENTRIES, valid_name};
use rd_interfaces::events::Event;
use rd_ipc_core::CallError;
use std::collections::VecDeque;

pub const MAX_EVENT_PAYLOAD: usize = 4 * 1024;
/// Small enough that a full reply fits in one frame.
pub const EVENTS_PER_REPLY: usize = 8;

/// The most recent events. Subscribers poll; slow ones lose the oldest.
#[derive(Default)]
pub struct Events {
    recent: VecDeque<Event>,
    last: u64,
}

impl Events {
    pub fn publish(
        &mut self,
        topic: String,
        payload: Vec<u8>,
        publisher: u32,
    ) -> Result<u64, CallError> {
        if !valid_name(&topic) || payload.len() > MAX_EVENT_PAYLOAD {
            return Err(CallError::InvalidArguments);
        }
        if self.recent.len() == MAX_ENTRIES {
            self.recent.pop_front();
        }
        self.last += 1;
        self.recent.push_back(Event {
            sequence: self.last,
            topic,
            publisher,
            payload,
        });
        Ok(self.last)
    }

    pub fn since(&self, topic: &str, after: u64) -> Vec<Event> {
        self.recent
            .iter()
            .filter(|e| e.sequence > after && e.topic == topic)
            .take(EVENTS_PER_REPLY)
            .cloned()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_are_filtered_paged_and_bounded() {
        let mut events = Events::default();
        for i in 0..MAX_ENTRIES + 10 {
            let topic = if i % 2 == 0 { "even" } else { "odd" };
            events.publish(topic.into(), vec![], 0).unwrap();
        }
        let page = events.since("even", 0);
        assert_eq!(page.len(), EVENTS_PER_REPLY);
        assert_eq!(page[0].sequence, 11);
        let last = page[EVENTS_PER_REPLY - 1].sequence;
        assert_eq!(events.since("even", last)[0].sequence, last + 2);
        assert!(
            events
                .publish("t".into(), vec![0; MAX_EVENT_PAYLOAD + 1], 0)
                .is_err()
        );
    }
}
