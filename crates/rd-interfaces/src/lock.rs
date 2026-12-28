//! The lock screen. Served by `rd-lockscreen`; only the system may ask.

use super::*;

pub const NAME: &str = "rustdroid.lock";

methods!("rustdroid.lock" version 1 {
    // Covers the screen until the user swipes it away.
    Lock = 0 (()) -> ();
});
