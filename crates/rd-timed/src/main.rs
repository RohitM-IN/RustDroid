//! Time service: wakes applications at the times they ask for, and has the work they leave done,
//! and keeps the clock right by the network.

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod alarms;
#[cfg(target_os = "linux")]
mod clock;
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod jobs;
#[cfg(target_os = "linux")]
mod privilege;
#[cfg(target_os = "linux")]
mod service;
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod sntp;

#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    // Init starts it as root with the user and group to become, `rd-timed UID GID`.
    let ids: Vec<u32> = std::env::args()
        .skip(1)
        .filter_map(|a| a.parse().ok())
        .collect();
    let [uid, gid] = ids[..] else {
        return Err(std::io::Error::other("usage: rd-timed UID GID"));
    };
    privilege::keep_clock(uid, gid)?;
    service::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
