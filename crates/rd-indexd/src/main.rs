//! Index service: knows what is in the folders applications share.

#[cfg(target_os = "linux")]
mod index;
#[cfg(target_os = "linux")]
mod service;

#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    service::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
