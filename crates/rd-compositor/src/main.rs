//! The compositor: owns the screen and the input devices, and serves `rustdroid.window`.

#[cfg(target_os = "linux")]
mod splash;

#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    server::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(target_os = "linux")]
mod server;
