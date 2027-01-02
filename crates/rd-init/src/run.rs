//! Init's life: start everything, look after it, and stop it all when asked.

use crate::boot;
use crate::control::{self, Call};
use crate::report;
use crate::supervisor::Supervisor;
use rd_common::OS_NAME;
use rd_platform_api::{Platform, PowerAction};
use rd_platform_linux::Linux;
use signal_hook::consts::{SIGUSR1, SIGUSR2};
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

/// One turn of looking after the services. Waits for a call from the application manager, so
/// that one is answered at once.
fn supervise(supervisor: &mut Supervisor<Linux>, calls: Option<&Receiver<Call>>) -> bool {
    let wait = Duration::from_millis(100);
    match calls.map(|c| c.recv_timeout(wait)) {
        Some(Ok(call)) => {
            supervisor.tick(Instant::now());
            if control::handle(supervisor, call) {
                return true;
            }
        }
        Some(Err(RecvTimeoutError::Timeout)) => {}
        _ => std::thread::sleep(wait),
    }
    supervisor.tick(Instant::now());
    false
}

fn shut_down(supervisor: &mut Supervisor<Linux>, action: PowerAction, mounted: &[String]) {
    println!("[SHUTDOWN] Stopping services");
    supervisor.stop_all();
    for path in mounted {
        if let Err(e) = supervisor.platform().unmount(path) {
            println!("[ERROR] Cannot unmount {path}: {e}");
        }
    }
    println!("[SHUTDOWN] {action:?}");
    if let Err(e) = supervisor.platform().power(action) {
        println!("[ERROR] {action:?} failed: {e}");
    }
}

pub fn run() -> ! {
    boot::banner();
    let requested = boot::catch_signals();
    boot::mount_filesystems();
    boot::link_ports();
    let services = boot::load_services();
    boot::create_runtime_directory();
    boot::start_wifi_router();

    // What has to be unmounted again, what is mounted inside first.
    let mut mounted = Vec::new();
    if boot::mount_data() {
        // Before anything is made in it or reads it.
        match crate::erase::finish(std::path::Path::new(crate::erase::DATA)) {
            Ok(true) => println!("[BOOT] Data erased"),
            Ok(false) => {}
            Err(e) => println!("[ERROR] Cannot erase the data partition: {e}"),
        }
        boot::create_data_directories(&services);
        mounted = boot::program_directories(&services);
        mounted.push("/data".into());
    }
    if boot::mount_card() {
        mounted.push("/sdcard".into());
    }
    if boot::mount_browser() {
        mounted.push("/opt/browser".into());
    }
    let calls = control::listen(&Linux)
        .inspect_err(|e| println!("[ERROR] Cannot listen for the application manager: {e}"))
        .ok();

    println!("[BOOT] Starting {} system services", services.len());
    let mut supervisor = Supervisor::new(Linux, services, Instant::now());
    supervisor.tick(Instant::now());
    let crashes = report::start();
    println!("\n[READY] {OS_NAME} is operational\n");

    // PID 1 must never return: the kernel panics if it does.
    loop {
        let action = match requested.swap(0, Ordering::SeqCst) as i32 {
            0 => {
                if supervise(&mut supervisor, calls.as_ref()) {
                    shut_down(&mut supervisor, PowerAction::Reboot, &mounted);
                }
                for crash in supervisor.take_crashes() {
                    // Dropped if the log service is far behind: init waits for no one.
                    let _ = crashes.try_send(crash);
                }
                continue;
            }
            SIGUSR1 => PowerAction::Halt,
            SIGUSR2 => PowerAction::PowerOff,
            _ => PowerAction::Reboot,
        };
        shut_down(&mut supervisor, action, &mounted);
    }
}
