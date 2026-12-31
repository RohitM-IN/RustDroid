//! State and rules of the system services, kept free of I/O so they can be tested directly.
//! Each service's are in a module of their own; here is what they share.

mod config;
mod events;
mod limit;
mod log;
mod registry;

pub use config::Config;
pub use events::{EVENTS_PER_REPLY, Events, MAX_EVENT_PAYLOAD};
pub use limit::Limiter;
pub use log::{Journal, sanitize};
pub use registry::{Registry, may_register};

use rd_interfaces::ids;
use rd_ipc_core::CallError;

/// Longest service name, configuration key or event topic.
pub(crate) const MAX_NAME: usize = 64;
pub(crate) const MAX_VALUE: usize = 1024;
/// As [`MAX_VALUE`], for a setting that holds a file: well inside one message.
pub(crate) const MAX_FILE: usize = 56 * 1024;
pub(crate) const MAX_ENTRIES: usize = 256;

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_cannot_escape_the_runtime_directory() {
        assert!(valid_name("rustdroid.log.sock"));
        for bad in ["", "..", ".x", "a/b", "A", &"a".repeat(65)] {
            assert!(!valid_name(bad), "{bad}");
        }
    }

    #[test]
    fn only_system_users_may_change_state() {
        assert!(require_system(0, 5).is_ok());
        assert!(require_system(5, 5).is_ok());
        assert_eq!(require_system(10_000, 5), Err(CallError::PermissionDenied));
    }
}
