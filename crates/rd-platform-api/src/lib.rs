//! The operating system operations RustDroid needs from a kernel.

use std::io;

/// A program to start, and the user to start it as.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Launch {
    pub program: String,
    pub args: Vec<String>,
    pub uid: u32,
    pub gid: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitReason {
    Code(i32),
    Signal(i32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChildExit {
    pub pid: u32,
    pub reason: ExitReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerAction {
    PowerOff,
    Reboot,
    Halt,
}

pub trait Platform {
    /// Makes device, process and runtime filesystems available.
    fn mount_essential_filesystems(&self) -> io::Result<()>;

    /// Starts a program and returns its process ID.
    fn spawn(&self, launch: &Launch) -> io::Result<u32>;

    /// Gives a user a device node, or every node directly inside a directory.
    fn grant_device(&self, path: &str, uid: u32, gid: u32) -> io::Result<()>;

    /// Creates a directory, if needed, with this owner and mode.
    fn create_directory(&self, path: &str, uid: u32, gid: u32, mode: u32) -> io::Result<()>;

    /// Mounts the data partition. `Ok(false)` if the machine has none.
    fn mount_data(&self, device: &str, target: &str) -> io::Result<bool>;

    /// Mounts a FAT memory card, whose files then belong to `uid` and `gid`. `Ok(false)` if there is none.
    fn mount_card(&self, _device: &str, _target: &str, _uid: u32, _gid: u32) -> io::Result<bool> {
        Ok(false)
    }

    /// Mounts a read-only part of the system kept on a disk of its own, which programs run from.
    fn mount_system(&self, _device: &str, _target: &str) -> io::Result<()> {
        Ok(())
    }

    /// Lets programs run from a directory of a partition that otherwise allows none.
    fn allow_programs(&self, directory: &str) -> io::Result<()>;

    fn unmount(&self, target: &str) -> io::Result<()>;

    /// Collects every child that has exited, including adopted orphans, without blocking.
    fn reap(&self) -> Vec<ChildExit>;

    /// Asks a process to exit.
    fn terminate(&self, pid: u32) -> io::Result<()>;

    /// Forces a process to exit.
    fn kill(&self, pid: u32) -> io::Result<()>;

    /// Flushes filesystems and changes the power state. Returns only on failure.
    fn power(&self, action: PowerAction) -> io::Result<()>;
}
