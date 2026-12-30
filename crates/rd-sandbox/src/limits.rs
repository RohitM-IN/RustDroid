//! How much of the device a program may use. Memory, tasks and processor time are limited by a
//! control group of its own, storage by a quota for its user on the data partition.

use nix::sys::quota::{Dqblk, QuotaType, QuotaValidFlags, quotactl_set};
use std::fs;
use std::io;

const GROUPS: &str = "/sys/fs/cgroup";
/// What the data partition is on.
const DATA_DEVICE: &str = "/dev/vda";
const CONTROLS: &str = "+cpu +memory +pids";

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// Bytes of memory. A program going over is ended.
    pub memory: u64,
    /// Processes and threads together.
    pub tasks: u32,
    /// Bytes it may keep on the data partition, wherever there, if there is a limit.
    pub storage: Option<u64>,
}

/// Moves this process, and so what it becomes, into a group called `name` with these limits.
fn group(name: &str, limits: Limits) -> io::Result<()> {
    let all = format!("{GROUPS}/apps");
    let own = format!("{all}/{name}");
    fs::write(format!("{GROUPS}/cgroup.subtree_control"), CONTROLS)?;
    fs::create_dir_all(&all)?;
    fs::write(format!("{all}/cgroup.subtree_control"), CONTROLS)?;
    fs::create_dir_all(&own)?;
    fs::write(format!("{own}/memory.max"), limits.memory.to_string())?;
    // All of it ends together, not whichever part happens to be largest.
    fs::write(format!("{own}/memory.oom.group"), "1")?;
    fs::write(format!("{own}/pids.max"), limits.tasks.to_string())?;
    fs::write(format!("{own}/cgroup.procs"), "0")
}

fn quota(uid: u32, bytes: u64) -> nix::Result<()> {
    let mut most = Dqblk::default();
    // Counted in blocks of 1 KiB.
    most.set_blocks_hard_limit(bytes >> 10);
    // And files by the number of 4 KiB ones that would fit.
    most.set_inodes_hard_limit(bytes >> 12);
    let fields = QuotaValidFlags::QIF_BLIMITS | QuotaValidFlags::QIF_ILIMITS;
    quotactl_set(
        QuotaType::USRQUOTA,
        DATA_DEVICE,
        uid.cast_signed(),
        &most,
        fields,
    )
}

/// Applies `limits` to this process. A data partition without quotas, such as one made by an
/// earlier version, is reported and leaves storage unlimited.
pub fn apply(name: &str, uid: u32, limits: Limits) -> io::Result<()> {
    if let Some(bytes) = limits.storage
        && let Err(error) = quota(uid, bytes)
    {
        println!("[SANDBOX] {name}: its storage is not limited: {error}");
    }
    group(name, limits)
}
