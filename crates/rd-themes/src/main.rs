//! The theme store. Part of the system: the window always exists, and is on screen while the
//! application manager has it in the foreground.

// Only the unit tests use these outside Linux.
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

mod catalogue;
mod store;

#[cfg(target_os = "linux")]
fn main() {
    rd_sdk::design::run(app::Themes::default())
}

#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(target_os = "linux")]
mod app;
#[cfg(target_os = "linux")]
mod art;
#[cfg(target_os = "linux")]
mod page;
