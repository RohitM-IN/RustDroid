//! Time service: wakes applications at the times they ask for.

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod alarms;
#[cfg(target_os = "linux")]
mod service;

#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    service::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
