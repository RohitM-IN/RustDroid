//! RustDroid init: PID 1. Mounts filesystems, supervises services and shuts the system down.

// Only the unit tests use these outside Linux.
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

#[cfg(target_os = "linux")]
mod boot;
mod config;
#[cfg(target_os = "linux")]
mod control;
mod erase;
#[cfg(target_os = "linux")]
mod report;
#[cfg(target_os = "linux")]
mod run;
mod supervisor;

#[cfg(target_os = "linux")]
fn main() {
    if std::process::id() != 1 {
        println!("rd-init must run as PID 1");
        std::process::exit(1);
    }
    run::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {
    println!("rd-init only runs on Linux");
    std::process::exit(1);
}
