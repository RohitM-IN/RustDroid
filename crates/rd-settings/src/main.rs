//! Settings. Part of the system: its window always exists, and is on screen while the
//! application manager has it in the foreground.
//!
//! This is the half that talks to the system. What pages list is in the section crates, and
//! how they look in `rd_settings`.
//!
//! - `screen`: the window, the page on it, and what choosing things does.
//! - `input`: taps, drags, flicks and keys.

#[cfg(target_os = "linux")]
mod input;
#[cfg(target_os = "linux")]
mod screen;

#[cfg(target_os = "linux")]
fn main() {
    rd_ui::keep_running("SETTINGS", input::session)
}

#[cfg(not(target_os = "linux"))]
fn main() {}
