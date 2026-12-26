//! What init does for the application manager. It has a socket of its own, which only that
//! manager and root may open.

use super::*;

pub const SOCKET: &str = "init.sock";

methods!("rustdroid.init" version 1 {
    // Starts an installed application, or finds it running. Returns its user.
    Start = 0 (String) -> u32;
    Stop = 1 (String) -> ();
    Running = 2 (()) -> Vec<String>;
});
