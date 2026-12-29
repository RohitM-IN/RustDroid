//! Sketch: a full screen drawing application. It is an installed package: the application
//! manager starts it, and the system bar takes the user home from it.

#[cfg(target_os = "linux")]
fn main() {
    let mut book = session::Book::open();
    rd_ui::keep_running("SKETCH", || session::session(&mut book))
}

#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod sketch;

#[cfg(target_os = "linux")]
mod session;
