//! Themes. Part of the system: the window always exists, and is on screen while the application
//! manager has it in the foreground.

// Only the unit tests use these outside Linux.
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

mod page;

#[cfg(target_os = "linux")]
fn main() {
    rd_ui::keep_running("THEMES", session::session)
}

#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(target_os = "linux")]
mod session;
