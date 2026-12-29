//! The application manager: opens applications, keeps one on screen and stops idle ones.

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod apps;

#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    service::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(target_os = "linux")]
mod service;
