//! Notification service: keeps what applications have to tell the user.

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod notices;
#[cfg(target_os = "linux")]
mod service;

#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    service::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
