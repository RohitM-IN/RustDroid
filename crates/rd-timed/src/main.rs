//! Time service: wakes applications at the times they ask for, and has the work they leave done.

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod alarms;
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod jobs;
#[cfg(target_os = "linux")]
mod service;

#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    service::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
