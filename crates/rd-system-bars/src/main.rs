//! The system's bars: status along the top, pulled down for a panel of quick settings, and the
//! Home bar along the bottom. The compositor keeps them above every application, so that there
//! is always a way home that nothing can cover or imitate.

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod alerts;
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod chime;
#[cfg(target_os = "linux")]
mod recents;
#[cfg(target_os = "linux")]
mod screenshot;
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod view;

#[cfg(target_os = "linux")]
fn main() {
    rd_ui::keep_running("BAR", bars::session)
}

#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(target_os = "linux")]
mod bars;
