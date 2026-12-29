//! Becoming an unprivileged user while keeping what configuring the network needs.

use nix::sys::prctl::set_keepcaps;
use nix::unistd::{Gid, Uid, setgid, setgroups, setuid};
use rustix::thread::{
    CapabilitySet, CapabilitySets, configure_capability_in_ambient_set, set_capabilities,
};
use std::io;

/// Capabilities belong to a thread, so this must be called before any other is started.
pub fn keep_network(uid: u32, gid: u32) -> io::Result<()> {
    set_keepcaps(true)?;
    setgroups(&[])?;
    setgid(Gid::from_raw(gid))?;
    setuid(Uid::from_raw(uid))?;
    set_keepcaps(false)?;
    // Changing routes; the port DHCP answers to; choosing the interface to send from.
    let kept = CapabilitySet::NET_ADMIN | CapabilitySet::NET_BIND_SERVICE | CapabilitySet::NET_RAW;
    let passed_on = CapabilitySet::NET_ADMIN | CapabilitySet::NET_RAW;
    set_capabilities(
        None,
        CapabilitySets {
            effective: kept,
            permitted: kept,
            inheritable: passed_on,
        },
    )?;
    // What `wpa_supplicant`, which this program starts, needs to work the Wi-Fi radio.
    for capability in [CapabilitySet::NET_ADMIN, CapabilitySet::NET_RAW] {
        configure_capability_in_ambient_set(capability, true)?;
    }
    Ok(())
}
