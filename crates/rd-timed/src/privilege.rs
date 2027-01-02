//! Becoming an unprivileged user while keeping the right to set the clock.

use nix::sys::prctl::set_keepcaps;
use nix::unistd::{Gid, Uid, setgid, setgroups, setuid};
use rustix::thread::{CapabilitySet, CapabilitySets, set_capabilities};
use std::io;

/// Capabilities belong to a thread, so this must be called before any other is started.
pub fn keep_clock(uid: u32, gid: u32) -> io::Result<()> {
    set_keepcaps(true)?;
    setgroups(&[])?;
    setgid(Gid::from_raw(gid))?;
    setuid(Uid::from_raw(uid))?;
    set_keepcaps(false)?;
    set_capabilities(
        None,
        CapabilitySets {
            effective: CapabilitySet::SYS_TIME,
            permitted: CapabilitySet::SYS_TIME,
            inheritable: CapabilitySet::empty(),
        },
    )?;
    Ok(())
}
