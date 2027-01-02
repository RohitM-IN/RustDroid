//! The `config` interface.

use super::*;

pub const NAME: &str = "rustdroid.config";

/// `dark` or `light`. Applications may read it, so that they can match.
pub const THEME: &str = "ui.theme";
/// Minutes the local time is ahead of UTC. Applications may read it too.
pub const TIME_OFFSET: &str = "time.offset";
/// `off` if the clock is not to be set by the network.
pub const TIME_AUTOMATIC: &str = "time.automatic";
/// `on` while the developer tool may be used.
pub const DEBUGGING: &str = "debug.bridge";
/// The IDs of the applications put in the dock, in order, separated by commas.
pub const DOCK: &str = "home.dock";
/// The page Settings goes to when it is next shown; empty for none.
pub const SETTINGS_ROUTE: &str = "settings.route";

/// How bright the screen is, in percent. Full if unset.
pub const BRIGHTNESS: &str = "screen.brightness";

/// Whether notifications make no sound, and whether they are also not to pop up: "on" if so.
pub const MUTED: &str = "notifications.muted";
pub const DO_NOT_DISTURB: &str = "notifications.disturb";

methods!("rustdroid.config" version 1 {
    Get = 0 (String) -> Option<String>;
    Set = 1 ((String, String)) -> ();
    // Subscribes to a version that differs after anything is set.
    Watch = 2 (()) -> u64;
});
