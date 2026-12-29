//! The system's on-screen keyboard. The compositor shows it while a program asks to be typed
//! into, and passes what it types to that program.

#[cfg(target_os = "linux")]
fn main() {
    rd_ui::keep_running("KEYBOARD", session::session)
}

#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(target_os = "linux")]
mod session;
