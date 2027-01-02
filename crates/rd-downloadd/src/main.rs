//! Download service: fetches files into the shared `Download` folder for applications, and
//! carries on whether or not they are running, and after a restart.

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod queue;
#[cfg(target_os = "linux")]
mod service;

#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    service::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
