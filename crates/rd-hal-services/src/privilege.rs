//! Becoming an unprivileged user while keeping what configuring the network needs.

use nix::sys::prctl::set_keepcaps;
use nix::unistd::{Gid, Uid, setgid, setgroups, setuid};
use rustix::thread::{CapabilitySet, CapabilitySets, set_capabilities};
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
    set_capabilities(
        None,
        CapabilitySets {
            effective: kept,
            permitted: kept,
            inheritable: CapabilitySet::empty(),
        },
    )?;
    Ok(())
}
