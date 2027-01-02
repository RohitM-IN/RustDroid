//! What init does for the application manager. It has a socket of its own, which only that
//! manager and root may open.

use super::*;

pub const SOCKET: &str = "init.sock";

methods!("rustdroid.init" version 3 {
    // Starts an installed application, or finds it running. Returns its user.
    Start = 0 (String) -> u32;
    Stop = 1 (String) -> ();
    Running = 2 (()) -> Vec<String>;
    // The bytes an application takes: itself, and what it has saved. Only init can see the
    // latter, and it tells no more than how much there is.
    Size = 3 (String) -> (u64, u64);
    // Restarts the device and erases the data partition before anything starts again.
    Erase = 4 (()) -> ();
});
