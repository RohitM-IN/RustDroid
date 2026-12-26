//! RustDroid init: PID 1. Mounts the pseudo filesystems, then supervises services.

#[cfg(target_os = "linux")]
mod linux;

#[cfg(target_os = "linux")]
fn main() {
    linux::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("rd-init only runs on Linux");
    std::process::exit(1);
}
