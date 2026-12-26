//! Linux-specific init code. Kernel interactions stay in this module.

use nix::errno::Errno;
use nix::mount::{MsFlags, mount};
use nix::sys::wait::{WaitStatus, waitpid};
use nix::unistd::Pid;
use rd_common::{OS_NAME, OS_VERSION, SERVICE_BINARY};
use std::process::Command;
use std::time::Duration;
use std::{fs, process, thread};

const RESTART_DELAY: Duration = Duration::from_secs(2);

fn log(message: &str) {
    println!("[BOOT] {message}");
}

/// The kernel does not mount these for an initramfs booted with `rdinit=`.
fn mount_pseudo_filesystems() -> Result<(), String> {
    for (fstype, target) in [("devtmpfs", "/dev"), ("proc", "/proc"), ("sysfs", "/sys")] {
        fs::create_dir_all(target).map_err(|e| format!("create {target}: {e}"))?;
        match mount(
            Some(fstype),
            target,
            Some(fstype),
            MsFlags::empty(),
            None::<&str>,
        ) {
            // EBUSY means it is already mounted.
            Ok(()) | Err(Errno::EBUSY) => {}
            Err(e) => return Err(format!("mount {target}: {e}")),
        }
    }
    Ok(())
}

// The child is reaped by `wait_for`, not through the `Child` handle.
#[allow(clippy::zombie_processes)]
fn start_service(test_restart: bool) -> Option<Pid> {
    log("Starting hello service");
    let mut command = Command::new(SERVICE_BINARY);
    if test_restart {
        command.args(["--exit-after", "2"]);
    }
    match command.spawn() {
        Ok(child) => {
            println!("[SERVICE] Started with PID {}", child.id());
            Some(Pid::from_raw(child.id() as i32))
        }
        Err(error) => {
            eprintln!("[ERROR] Failed to start service: {error}");
            None
        }
    }
}

/// Blocks until `target` terminates, reaping any orphans that exit in the meantime.
fn wait_for(target: Pid) -> Result<WaitStatus, Errno> {
    loop {
        match waitpid(None, None) {
            Ok(status @ (WaitStatus::Exited(pid, _) | WaitStatus::Signaled(pid, _, _)))
                if pid == target =>
            {
                return Ok(status);
            }
            Ok(_) | Err(Errno::EINTR) => {}
            Err(error) => return Err(error),
        }
    }
}

/// PID 1 must never return: the kernel panics if it does.
fn supervise(test_restart: bool, mut service: Option<Pid>) -> ! {
    loop {
        if let Some(pid) = service {
            match wait_for(pid) {
                Ok(status) => println!("[SUPERVISOR] Service exited: {status:?}"),
                Err(error) => eprintln!("[ERROR] Service monitoring failed: {error}"),
            }
        }
        thread::sleep(RESTART_DELAY);
        println!("[SUPERVISOR] Restarting service");
        service = start_service(test_restart);
    }
}

pub fn run() -> ! {
    println!("\n=================================");
    println!("{OS_NAME} OS v{OS_VERSION}");
    println!("=================================");
    log("Rust initialization started");
    log(&format!("Platform: Linux {}", std::env::consts::ARCH));

    // Only PID 1 may touch the mount table.
    if process::id() == 1 {
        match mount_pseudo_filesystems() {
            Ok(()) => log("Filesystem initialized"),
            Err(error) => eprintln!("[ERROR] Filesystem initialization failed: {error}"),
        }
    }

    let test_restart = std::env::args().any(|arg| arg == "--test-restart");
    log("Starting system services");
    let service = start_service(test_restart);
    println!("\n[READY] {OS_NAME} is operational\n");
    supervise(test_restart, service)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[allow(clippy::zombie_processes)]
    fn wait_for_reaps_other_children_first() {
        let spawn = |script| {
            let child = Command::new("sh").args(["-c", script]).spawn().unwrap();
            Pid::from_raw(child.id() as i32)
        };
        let other = spawn("exit 0");
        let target = spawn("sleep 0.3; exit 7");

        assert_eq!(wait_for(target), Ok(WaitStatus::Exited(target, 7)));
        assert_eq!(waitpid(other, None), Err(Errno::ECHILD));
    }
}
