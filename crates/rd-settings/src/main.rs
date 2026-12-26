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
    loop {
        // Fails while the compositor or a service is away; a new session creates a new window.
        let Err(error) = input::session();
        println!("[SETTINGS] waiting: {error}");
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}

#[cfg(not(target_os = "linux"))]
fn main() {}
