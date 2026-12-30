//! Linux implementation of the platform API.
#![cfg(target_os = "linux")]

use nix::errno::Errno;
use nix::mount::{MsFlags, mount, umount};
use nix::sys::reboot::{RebootMode, reboot};
use nix::sys::signal::{Signal, kill};
use nix::sys::wait::{WaitPidFlag, WaitStatus, waitpid};
use nix::unistd::{Pid, sync};
use rd_platform_api::{ChildExit, ExitReason, Launch, Platform, PowerAction};
use std::os::unix::fs::{PermissionsExt, chown};
use std::os::unix::process::CommandExt;
use std::path::Path;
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
            ("cgroup2", "/sys/fs/cgroup"),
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
    fn spawn(&self, launch: &Launch) -> io::Result<u32> {
        let mut command = Command::new(&launch.program);
        command.args(&launch.args);
        // As root, the standard library also drops supplementary groups.
        if launch.uid != 0 {
            command.uid(launch.uid).gid(launch.gid);
        }
        Ok(command.spawn()?.id())
    }

    fn grant_device(&self, path: &str, uid: u32, gid: u32) -> io::Result<()> {
        let grant = |node: &Path| {
            chown(node, Some(uid), Some(gid))?;
            fs::set_permissions(node, fs::Permissions::from_mode(0o600))
        };
        if Path::new(path).is_dir() {
            fs::read_dir(path)?.try_for_each(|entry| grant(&entry?.path()))
        } else {
            grant(Path::new(path))
        }
    }

    fn create_directory(&self, path: &str, uid: u32, gid: u32, mode: u32) -> io::Result<()> {
        fs::create_dir_all(path)?;
        chown(path, Some(uid), Some(gid))?;
        // After `chown`, which may clear mode bits.
        fs::set_permissions(path, fs::Permissions::from_mode(mode))
    }

    fn mount_data(&self, device: &str, target: &str) -> io::Result<bool> {
        if !Path::new(device).exists() {
            return Ok(false);
        }
        fs::create_dir_all(target)?;
        let flags = MsFlags::MS_NOSUID | MsFlags::MS_NODEV | MsFlags::MS_NOEXEC;
        // Without `usrquota`, what each user has is counted but no limit is enforced.
        let limits = Some("usrquota");
        mount(Some(device), target, Some("ext4"), flags, limits)?;
        Ok(true)
    }

    fn mount_card(&self, device: &str, target: &str, uid: u32, gid: u32) -> io::Result<bool> {
        if !Path::new(device).exists() {
            return Ok(false);
        }
        fs::create_dir_all(target)?;
        // Flushed as it is written, as a card may be taken out without warning.
        let flags = MsFlags::MS_NOSUID | MsFlags::MS_NODEV | MsFlags::MS_NOEXEC;
        let options = format!("uid={uid},gid={gid},umask=007,utf8,flush");
        mount(
            Some(device),
            target,
            Some("vfat"),
            flags,
            Some(options.as_str()),
        )?;
        Ok(true)
    }

    fn mount_system(&self, device: &str, target: &str) -> io::Result<()> {
        fs::create_dir_all(target)?;
        let flags = MsFlags::MS_RDONLY | MsFlags::MS_NOSUID | MsFlags::MS_NODEV;
        mount(Some(device), target, Some("ext4"), flags, None::<&str>)?;
        Ok(())
    }

    fn allow_programs(&self, directory: &str) -> io::Result<()> {
        let none = None::<&str>;
        // A mount of its own, which can then be given flags of its own.
        mount(Some(directory), directory, none, MsFlags::MS_BIND, none)?;
        let flags = MsFlags::MS_REMOUNT | MsFlags::MS_BIND | MsFlags::MS_NOSUID | MsFlags::MS_NODEV;
        mount(none, directory, none, flags, none)?;
        Ok(())
    }

    fn unmount(&self, target: &str) -> io::Result<()> {
        Ok(umount(target)?)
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
        let sh = |script: &str| {
            let launch = Launch {
                program: "sh".into(),
                args: vec!["-c".into(), script.into()],
                uid: 0,
                gid: 0,
            };
            Linux.spawn(&launch).unwrap()
        };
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
