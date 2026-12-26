//! The operating system operations RustDroid needs from a kernel.

use std::io;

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
    fn spawn(&self, program: &str, args: &[String]) -> io::Result<u32>;

    /// Collects every child that has exited, including adopted orphans, without blocking.
    fn reap(&self) -> Vec<ChildExit>;

    /// Asks a process to exit.
    fn terminate(&self, pid: u32) -> io::Result<()>;

    /// Forces a process to exit.
    fn kill(&self, pid: u32) -> io::Result<()>;

    /// Flushes filesystems and changes the power state. Returns only on failure.
    fn power(&self, action: PowerAction) -> io::Result<()>;
}
