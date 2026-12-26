//! How permissions are worded, the same wherever they are shown.

use rd_interfaces::permissions::{NETWORK_STATE, STORAGE_INFO, State};

/// The permission's name, as people read it.
pub fn permission_name(permission: &str) -> &'static str {
    match permission {
        NETWORK_STATE => "Network connections",
        STORAGE_INFO => "Storage space",
        _ => "Unknown",
    }
}

/// Where a permission stands, as people read it.
pub fn permission_state(state: State) -> &'static str {
    match state {
        State::Granted => "Allowed",
        State::Once => "Allowed this time",
        State::Denied => "Not allowed",
        State::Undecided | State::Asking => "Ask every time",
    }
}
