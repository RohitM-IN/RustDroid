//! RustDroid init: PID 1. Mounts filesystems, supervises services and shuts the system down.

// Only the unit tests use these outside Linux.
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

mod config;
#[cfg(target_os = "linux")]
mod control;
mod supervisor;

#[cfg(target_os = "linux")]
fn main() {
    use rd_common::{OS_NAME, OS_VERSION};
    use rd_platform_api::{Platform, PowerAction};
    use rd_platform_linux::Linux;
    use signal_hook::consts::{SIGINT, SIGTERM, SIGUSR1, SIGUSR2};
    use std::path::Path;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, Instant};

    const SERVICES: &str = "/etc/rustdroid/services";
    /// The first virtio disk.
    const DATA_DEVICE: &str = "/dev/vda";

    if std::process::id() != 1 {
        println!("rd-init must run as PID 1");
        std::process::exit(1);
    }

    println!("\n=================================");
    println!("{OS_NAME} OS v{OS_VERSION}");
    println!("=================================");
    println!("[BOOT] Rust initialization started");
    println!("[BOOT] Platform: Linux {}", std::env::consts::ARCH);

    // The signals BusyBox `halt`, `poweroff` and `reboot` send, and Ctrl+Alt+Del.
    let requested = Arc::new(AtomicUsize::new(0));
    for signal in [SIGUSR1, SIGUSR2, SIGTERM, SIGINT] {
        if let Err(e) =
            signal_hook::flag::register_usize(signal, requested.clone(), signal as usize)
        {
            println!("[ERROR] Cannot handle signal {signal}: {e}");
        }
    }

    match Linux.mount_essential_filesystems() {
        Ok(()) => println!("[BOOT] Filesystem initialized"),
        Err(e) => println!("[ERROR] Filesystem initialization failed: {e}"),
    }

    let (mut specs, mut errors) = config::load(Path::new(SERVICES))
        .unwrap_or_else(|e| (vec![], vec![format!("{SERVICES}: {e}")]));

    // `--test NAME` adds each service's arguments for that boot test.
    let args: Vec<String> = std::env::args().collect();
    if let Some(test) = args.windows(2).find(|p| p[0] == "--test").map(|p| &p[1]) {
        for spec in &mut specs {
            if let Some(extra) = spec.test_args.get(test) {
                spec.args.extend(extra.clone());
            }
            if let Some(&uid) = spec.test_uid.get(test) {
                spec.uid = uid;
            }
        }
    }

    let (specs, order_errors) = config::start_order(specs);
    errors.extend(order_errors);
    for error in &errors {
        println!("[ERROR] {error}");
    }

    // Sticky, so that a service cannot remove another's socket.
    let group = supervisor::SERVICE_GROUP;
    if let Err(e) = Linux.create_directory("/run/rd", 0, group, 0o1775) {
        println!("[ERROR] Cannot create the runtime directory: {e}");
    }
    let data_mounted = match Linux.mount_data(DATA_DEVICE, "/data") {
        Ok(true) => {
            println!("[BOOT] Data partition mounted");
            true
        }
        Ok(false) => {
            println!("[BOOT] No data partition; nothing will be kept");
            false
        }
        Err(e) => {
            println!("[ERROR] Cannot mount the data partition: {e}");
            false
        }
    };
    if data_mounted {
        let own = specs
            .iter()
            .filter(|s| s.data)
            .map(|s| (s.name.as_str(), s.uid, 0o700));
        let shared = specs
            .iter()
            .filter_map(|s| s.shared_data.as_deref().map(|name| (name, s.uid, 0o755)));
        for (name, uid, mode) in own.chain(shared) {
            let path = format!("/data/{name}");
            if let Err(e) = Linux.create_directory(&path, uid, group, mode) {
                println!("[ERROR] Cannot create {path}: {e}");
            }
        }
        for spec in &specs {
            if let Some(name) = &spec.shared_data
                && let Err(e) = Linux.allow_programs(&format!("/data/{name}"))
            {
                println!("[ERROR] Cannot allow programs in /data/{name}: {e}");
            }
        }
    }

    let calls = control::listen(&Linux)
        .inspect_err(|e| println!("[ERROR] Cannot listen for the application manager: {e}"))
        .ok();
    let programs: Vec<String> = specs
        .iter()
        .filter_map(|s| s.shared_data.as_ref().map(|name| format!("/data/{name}")))
        .collect();

    println!("[BOOT] Starting {} system services", specs.len());
    let mut supervisor = supervisor::Supervisor::new(Linux, specs, Instant::now());
    supervisor.tick(Instant::now());
    println!("\n[READY] {OS_NAME} is operational\n");

    // PID 1 must never return: the kernel panics if it does.
    loop {
        let action = match requested.swap(0, Ordering::SeqCst) as i32 {
            0 => {
                // Waits for a call, so that one is answered at once.
                let wait = Duration::from_millis(100);
                match calls.as_ref().map(|c| c.recv_timeout(wait)) {
                    Some(Ok(call)) => {
                        supervisor.tick(Instant::now());
                        control::handle(&mut supervisor, call);
                    }
                    Some(Err(std::sync::mpsc::RecvTimeoutError::Timeout)) => {}
                    _ => std::thread::sleep(wait),
                }
                supervisor.tick(Instant::now());
                continue;
            }
            SIGUSR1 => PowerAction::Halt,
            SIGUSR2 => PowerAction::PowerOff,
            _ => PowerAction::Reboot,
        };
        println!("[SHUTDOWN] Stopping services");
        supervisor.stop_all();
        if data_mounted {
            // What is mounted inside goes first.
            for path in programs.iter().map(String::as_str).chain(["/data"]) {
                if let Err(e) = supervisor.platform().unmount(path) {
                    println!("[ERROR] Cannot unmount {path}: {e}");
                }
            }
        }
        println!("[SHUTDOWN] {action:?}");
        if let Err(e) = supervisor.platform().power(action) {
            println!("[ERROR] {action:?} failed: {e}");
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn main() {
    println!("rd-init only runs on Linux");
    std::process::exit(1);
}
