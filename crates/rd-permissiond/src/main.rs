//! The permission service: what each application may see, as the user decided.

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod grants;

#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    service::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(target_os = "linux")]
mod service;
