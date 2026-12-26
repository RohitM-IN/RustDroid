//! State and rules of the system services, kept free of I/O so they can be tested directly.

use rd_interfaces::events::Event;
use rd_interfaces::ids;
use rd_interfaces::manager::Registration;
use rd_ipc_core::CallError;
use std::collections::{BTreeMap, VecDeque};

/// Longest service name, configuration key or event topic.
const MAX_NAME: usize = 64;
const MAX_VALUE: usize = 1024;
const MAX_ENTRIES: usize = 256;
pub const MAX_EVENT_PAYLOAD: usize = 4 * 1024;
/// Small enough that a full reply fits in one frame.
pub const EVENTS_PER_REPLY: usize = 8;

/// A service name may only be claimed by its owner, with the socket named after it.
pub fn may_register(entry: &Registration, caller_uid: u32, own_uid: u32) -> Result<(), CallError> {
    let owner =
        caller_uid == 0 || caller_uid == own_uid || ids::owner(&entry.name) == Some(caller_uid);
    if owner && entry.socket == format!("{}.sock", entry.name) {
        Ok(())
    } else {
        Err(CallError::PermissionDenied)
    }
}

/// Lowercase letters, digits, `.`, `-` and `_`, starting with a letter or digit.
/// Names become file names, so path separators are excluded.
pub fn valid_name(name: &str) -> bool {
    name.len() <= MAX_NAME
        && name.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b".-_".contains(&b))
}

/// Only system services (and, in tests, the daemon's own user) may change system state.
pub fn require_system(caller_uid: u32, own_uid: u32) -> Result<(), CallError> {
    if ids::is_system(caller_uid) || caller_uid == own_uid {
        Ok(())
    } else {
        Err(CallError::PermissionDenied)
    }
}

#[derive(Default)]
pub struct Registry {
    services: BTreeMap<String, String>,
}

impl Registry {
    /// Records a service. A live name cannot be taken over by another socket.
    pub fn register(
        &mut self,
        entry: Registration,
        alive: impl Fn(&str) -> bool,
    ) -> Result<(), CallError> {
        if !valid_name(&entry.name) || !valid_name(&entry.socket) {
            return Err(CallError::InvalidArguments);
        }
        match self.services.get(&entry.name) {
            Some(socket) if *socket != entry.socket && alive(socket) => {
                return Err(CallError::Failed("name is in use".into()));
            }
            None if self.services.len() >= MAX_ENTRIES => {
                return Err(CallError::Failed("registry is full".into()));
            }
            _ => {}
        }
        self.services.insert(entry.name, entry.socket);
        Ok(())
    }

    /// Returns the socket of a service, forgetting it if it has died.
    pub fn lookup(&mut self, name: &str, alive: impl Fn(&str) -> bool) -> Option<String> {
        let socket = self.services.get(name)?;
        if alive(socket) {
            return Some(socket.clone());
        }
        self.services.remove(name);
        None
    }

    pub fn list(&mut self, alive: impl Fn(&str) -> bool) -> Vec<String> {
        self.services.retain(|_, socket| alive(socket));
        self.services.keys().cloned().collect()
    }
}

#[derive(Default)]
pub struct Config {
    values: BTreeMap<String, String>,
}

impl Config {
    /// Parses `key = value` lines; `#` starts a comment line.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut config = Self::default();
        for (number, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            line.split_once('=')
                .and_then(|(k, v)| config.set(k.trim(), v.trim()).ok())
                .ok_or_else(|| format!("line {}: invalid entry", number + 1))?;
        }
        Ok(config)
    }

    /// Adds the entries of `other`, replacing those already present.
    pub fn merge(&mut self, other: &Self) {
        self.values.extend(other.values.clone());
    }

    /// The entries in the form [`Config::parse`] reads.
    pub fn serialize(&self) -> String {
        self.values
            .iter()
            .map(|(key, value)| format!("{key} = {value}\n"))
            .collect()
    }

    pub fn get(&self, key: &str) -> Option<String> {
        self.values.get(key).cloned()
    }

    pub fn set(&mut self, key: &str, value: &str) -> Result<(), CallError> {
        // Anything that would not survive being written to a file and parsed again.
        let unstable = value != value.trim() || value.chars().any(char::is_control);
        let full = self.values.len() >= MAX_ENTRIES && !self.values.contains_key(key);
        if !valid_name(key) || value.len() > MAX_VALUE || unstable || full {
            return Err(CallError::InvalidArguments);
        }
        self.values.insert(key.into(), value.into());
        Ok(())
    }
}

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

/// Makes a message safe to print on one console line.
pub fn sanitize(message: &str) -> String {
    message
        .chars()
        .take(MAX_VALUE)
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, socket: &str) -> Registration {
        Registration {
            name: name.into(),
            socket: socket.into(),
        }
    }

    #[test]
    fn names_cannot_escape_the_runtime_directory() {
        assert!(valid_name("rustdroid.log.sock"));
        for bad in ["", "..", ".x", "a/b", "A", &"a".repeat(65)] {
            assert!(!valid_name(bad), "{bad}");
        }
    }

    #[test]
    fn live_names_are_protected_and_dead_ones_removed() {
        let mut registry = Registry::default();
        registry.register(entry("a", "one"), |_| true).unwrap();
        registry.register(entry("a", "one"), |_| true).unwrap();
        assert!(registry.register(entry("a", "two"), |_| true).is_err());
        registry.register(entry("a", "two"), |_| false).unwrap();
        assert_eq!(registry.lookup("a", |_| true), Some("two".into()));
        assert_eq!(registry.lookup("a", |_| false), None);
        assert_eq!(registry.list(|_| true), Vec::<String>::new());
    }

    #[test]
    fn only_system_users_may_change_state() {
        assert!(require_system(0, 5).is_ok());
        assert!(require_system(5, 5).is_ok());
        assert_eq!(require_system(10_000, 5), Err(CallError::PermissionDenied));
    }

    #[test]
    fn names_belong_to_their_owner() {
        let log = entry("rustdroid.log", "rustdroid.log.sock");
        assert!(may_register(&log, ids::LOG, ids::MANAGER).is_ok());
        assert!(may_register(&log, ids::HELLO, ids::MANAGER).is_err());
        assert!(may_register(&entry("rustdroid.log", "x"), ids::LOG, ids::MANAGER).is_err());
    }

    #[test]
    fn config_round_trips_and_rejects_unstorable_values() {
        let mut config = Config::default();
        assert!(config.set("a", "x\ny = 1").is_err());
        assert!(config.set("a", " x").is_err());
        config.set("a", "b = c").unwrap();
        let read = Config::parse(&config.serialize()).unwrap();
        assert_eq!(read.get("a"), Some("b = c".into()));
    }

    #[test]
    fn config_parses_and_validates() {
        let config = Config::parse("# c\n\nos.name = RustDroid\n").unwrap();
        assert_eq!(config.get("os.name"), Some("RustDroid".into()));
        assert!(Config::parse("no-equals").is_err());
        assert!(Config::parse("Bad Key = 1").is_err());
    }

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

    #[test]
    fn log_messages_cannot_forge_lines() {
        assert_eq!(sanitize("a\n[READY]\x1b"), "a [READY] ");
    }
}
