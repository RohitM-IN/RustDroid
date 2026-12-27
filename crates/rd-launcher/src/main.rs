//! The home screen. The compositor keeps it beneath every other window.

// Only the unit tests use these outside Linux.
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

#[cfg(target_os = "linux")]
mod screen;

#[cfg(target_os = "linux")]
fn main() {
    rd_ui::keep_running("LAUNCHER", screen::session)
}

#[cfg(not(target_os = "linux"))]
fn main() {}
