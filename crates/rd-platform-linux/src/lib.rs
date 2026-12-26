//! Linux implementation of the platform API.
#![cfg(target_os = "linux")]

use nix::errno::Errno;
use nix::mount::{MsFlags, mount};
use nix::sys::reboot::{RebootMode, reboot};
use nix::sys::signal::{Signal, kill};
use nix::sys::wait::{WaitPidFlag, WaitStatus, waitpid};
use nix::unistd::{Pid, sync};
use rd_platform_api::{ChildExit, ExitReason, Platform, PowerAction};
use std::process::Command;
use std::{fs, io};

pub struct Linux;

fn signal(pid: u32, signal: Signal) -> io::Result<()> {
    // Zero and negative values would address process groups.
    let pid = i32::try_from(pid)
        .ok()
        .filter(|&pid| pid > 0)
        .ok_or(io::ErrorKind::InvalidInput)?;
    Ok(kill(Pid::from_raw(pid), signal)?)
}

impl Platform for Linux {
    /// The kernel does not mount these for an initramfs booted with `rdinit=`.
    fn mount_essential_filesystems(&self) -> io::Result<()> {
        for (fstype, target) in [
            ("devtmpfs", "/dev"),
            ("proc", "/proc"),
            ("sysfs", "/sys"),
            ("tmpfs", "/run"),
        ] {
            fs::create_dir_all(target)?;
            let flags = MsFlags::MS_NOSUID;
            match mount(Some(fstype), target, Some(fstype), flags, None::<&str>) {
                // EBUSY means it is already mounted.
                Ok(()) | Err(Errno::EBUSY) => {}
                Err(e) => return Err(io::Error::other(format!("mount {target}: {e}"))),
            }
        }
        Ok(())
    }

    // Children are reaped by `reap`, not through the `Child` handle.
    #[allow(clippy::zombie_processes)]
    fn spawn(&self, program: &str, args: &[String]) -> io::Result<u32> {
        Ok(Command::new(program).args(args).spawn()?.id())
    }

    fn reap(&self) -> Vec<ChildExit> {
        let mut exits = Vec::new();
        loop {
            let (pid, reason) = match waitpid(None, Some(WaitPidFlag::WNOHANG)) {
                Ok(WaitStatus::Exited(pid, code)) => (pid, ExitReason::Code(code)),
                Ok(WaitStatus::Signaled(pid, signal, _)) => {
                    (pid, ExitReason::Signal(signal as i32))
                }
                Err(Errno::EINTR) => continue,
                // Nothing has exited, or there are no children.
                _ => return exits,
            };
            exits.push(ChildExit {
                pid: pid.as_raw() as u32,
                reason,
            });
        }
    }

    fn terminate(&self, pid: u32) -> io::Result<()> {
        signal(pid, Signal::SIGTERM)
    }

    fn kill(&self, pid: u32) -> io::Result<()> {
        signal(pid, Signal::SIGKILL)
    }

    fn power(&self, action: PowerAction) -> io::Result<()> {
        sync();
        let mode = match action {
            PowerAction::PowerOff => RebootMode::RB_POWER_OFF,
            PowerAction::Reboot => RebootMode::RB_AUTOBOOT,
            PowerAction::Halt => RebootMode::RB_HALT_SYSTEM,
        };
        match reboot(mode) {
            Ok(never) => match never {},
            Err(e) => Err(e.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// One test, because `reap` collects every child of the test process.
    #[test]
    fn spawns_terminates_and_reaps() {
        let sh = |script: &str| Linux.spawn("sh", &["-c".into(), script.into()]).unwrap();
        let exits_itself = sh("exit 7");
        let terminated = sh("exec sleep 30");
        Linux.terminate(terminated).unwrap();

        let mut exits = Vec::new();
        for _ in 0..500 {
            exits.extend(Linux.reap());
            if exits.len() == 2 {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        exits.sort_by_key(|e| e.pid != exits_itself);
        assert_eq!(exits[0].reason, ExitReason::Code(7));
        assert_eq!(exits[1].reason, ExitReason::Signal(Signal::SIGTERM as i32));
        assert!(Linux.kill(0).is_err());
    }
}
