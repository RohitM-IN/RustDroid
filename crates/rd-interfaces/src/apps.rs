//! The `apps` interface.

use super::*;

pub const NAME: &str = "rustdroid.apps";

/// Settings, which is part of the system and listed with the installed applications.
pub const SETTINGS: &str = "settings";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct App {
    pub id: String,
    pub name: String,
    /// As in its manifest; empty for none.
    pub icon: String,
}

methods!("rustdroid.apps" version 4 {
    Open = 0 (String) -> ();
    Home = 1 (()) -> ();
    List = 2 (()) -> Vec<App>;
    // The application on screen.
    Current = 3 (()) -> Option<String>;
    // Force stop.
    Stop = 4 (String) -> ();
});
