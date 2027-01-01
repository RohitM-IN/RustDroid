//! The `permissions` interface.

use super::*;

pub const NAME: &str = "rustdroid.permissions";

/// As written in a manifest.
pub const NETWORK_STATE: &str = "network-state";
pub const STORAGE_INFO: &str = "storage-info";
/// Asked for by `internet = true`, not in the list of permissions. It is given until the user
/// takes it away in Settings, so there is never a question about it.
pub const INTERNET: &str = "internet";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum State {
    Granted,
    /// Allowed until a while after the application leaves the screen.
    Once,
    Denied,
    /// The user has not said.
    Undecided,
    /// The question is on screen; the answer will follow.
    Asking,
}

/// What the dialog offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Answer {
    Always,
    Once,
    Deny,
}

/// What Settings offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Choice {
    Allow,
    Ask,
    Deny,
}

/// A question for the user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ask {
    pub uid: u32,
    pub id: String,
    pub name: String,
    pub permission: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppPermissions {
    pub uid: u32,
    pub id: String,
    pub name: String,
    /// As in its manifest; empty for none.
    pub icon: String,
    pub permissions: Vec<(String, State)>,
}

methods!("rustdroid.permissions" version 3 {
    // The caller's own, asking the user unless they have refused for good.
    Request = 0 (String) -> State;
    // Whether a user holds a permission. For services.
    Check = 1 ((u32, String)) -> bool;
    // The open question, once it differs from the one given. Waits a while for that.
    Wait = 2 (Option<Ask>) -> Option<Ask>;
    // The dialog's answer to the open question.
    Decide = 3 ((u32, String, Answer)) -> ();
    List = 4 (()) -> Vec<AppPermissions>;
    // The caller's own, without asking anyone.
    Status = 5 (String) -> State;
    Set = 6 ((u32, String, Choice)) -> ();
});
