//! The permission question: a card over the dimmed application that asked. The compositor keeps
//! its window above that application, and applications cannot draw there.

#[cfg(target_os = "linux")]
mod layout;

#[cfg(target_os = "linux")]
fn main() {
    rd_ui::keep_running("DIALOG", session::session)
}

#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(target_os = "linux")]
mod session;
