//! The `config` interface.

use super::*;

pub const NAME: &str = "rustdroid.config";

/// `dark` or `light`. Applications may read it, so that they can match.
pub const THEME: &str = "ui.theme";
/// The icon pack in force, when it is not one of the system's: its file as one line.
pub const ICONS: &str = "ui.icons";
/// Minutes the local time is ahead of UTC. Applications may read it too.
pub const TIME_OFFSET: &str = "time.offset";
/// The IDs of the applications put in the dock, in order, separated by commas.
pub const DOCK: &str = "home.dock";
/// The page Settings goes to when it is next shown; empty for none.
pub const SETTINGS_ROUTE: &str = "settings.route";

methods!("rustdroid.config" version 1 {
    Get = 0 (String) -> Option<String>;
    Set = 1 ((String, String)) -> ();
    // Subscribes to a version that differs after anything is set.
    Watch = 2 (()) -> u64;
});
