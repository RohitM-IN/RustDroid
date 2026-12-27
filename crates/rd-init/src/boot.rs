//! The steps of starting up, in the order `run` takes them.

use crate::config::{self, ServiceSpec};
use crate::supervisor::SERVICE_GROUP;
use rd_common::{OS_NAME, OS_VERSION};
use rd_platform_api::Platform;
use rd_platform_linux::Linux;
use signal_hook::consts::{SIGINT, SIGTERM, SIGUSR1, SIGUSR2};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::AtomicUsize;

const SERVICES: &str = "/etc/rustdroid/services";
/// The first virtio disk.
const DATA_DEVICE: &str = "/dev/vda";
/// The second, standing in for a memory card.
const CARD_DEVICE: &str = "/dev/vdb";

pub fn banner() {
    println!("\n=================================");
    println!("{OS_NAME} OS v{OS_VERSION}");
    println!("=================================");
    println!("[BOOT] Rust initialization started");
    println!("[BOOT] Platform: Linux {}", std::env::consts::ARCH);
}

/// Catches the signals BusyBox `halt`, `poweroff` and `reboot` send, and Ctrl+Alt+Del. The
/// result holds the last one received, or zero.
pub fn catch_signals() -> Arc<AtomicUsize> {
    let requested = Arc::new(AtomicUsize::new(0));
    for signal in [SIGUSR1, SIGUSR2, SIGTERM, SIGINT] {
        if let Err(e) =
            signal_hook::flag::register_usize(signal, requested.clone(), signal as usize)
        {
            println!("[ERROR] Cannot handle signal {signal}: {e}");
        }
    }
    requested
}

pub fn mount_filesystems() {
    match Linux.mount_essential_filesystems() {
        Ok(()) => println!("[BOOT] Filesystem initialized"),
        Err(e) => println!("[ERROR] Filesystem initialization failed: {e}"),
    }
}

/// `--test NAME` adds each service's arguments, and changes its user, for that boot test.
fn apply_test(services: &mut [ServiceSpec]) {
    let args: Vec<String> = std::env::args().collect();
    let Some(test) = args.windows(2).find(|p| p[0] == "--test").map(|p| &p[1]) else {
        return;
    };
    for service in services {
        if let Some(extra) = service.test_args.get(test) {
            service.args.extend(extra.clone());
        }
        if let Some(&uid) = service.test_uid.get(test) {
            service.uid = uid;
        }
    }
}

/// The services of the image, in the order they are to start.
pub fn load_services() -> Vec<ServiceSpec> {
    let (mut services, mut errors) = config::load(Path::new(SERVICES))
        .unwrap_or_else(|e| (vec![], vec![format!("{SERVICES}: {e}")]));
    apply_test(&mut services);
    let (services, order_errors) = config::start_order(services);
    errors.extend(order_errors);
    for error in &errors {
        println!("[ERROR] {error}");
    }
    services
}

/// Where services put their sockets. Sticky, so that one cannot remove another's.
pub fn create_runtime_directory() {
    if let Err(e) = Linux.create_directory("/run/rd", 0, SERVICE_GROUP, 0o1775) {
        println!("[ERROR] Cannot create the runtime directory: {e}");
    }
}

/// Mounts the SD card at `/sdcard`, if there is one. Says whether it did.
pub fn mount_card() -> bool {
    match Linux.mount_card(CARD_DEVICE, "/sdcard", rd_interfaces::ids::SHARED_FILES) {
        Ok(mounted) => {
            if mounted {
                println!("[BOOT] SD card mounted");
            }
            mounted
        }
        Err(e) => {
            println!("[ERROR] Cannot mount the SD card: {e}");
            false
        }
    }
}

/// Mounts the data partition, if there is one. Says whether it did.
pub fn mount_data() -> bool {
    match Linux.mount_data(DATA_DEVICE, "/data") {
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
    }
}

/// The directories on the data partition that programs are installed in.
pub fn program_directories(services: &[ServiceSpec]) -> Vec<String> {
    services
        .iter()
        .filter_map(|s| s.shared_data.as_ref().map(|name| format!("/data/{name}")))
        .collect()
}

/// Gives each service that wants one its directory on the data partition: private, or readable
/// by all and able to hold programs.
pub fn create_data_directories(services: &[ServiceSpec]) {
    let private = services
        .iter()
        .filter(|s| s.data)
        .map(|s| (s.name.as_str(), s.uid, 0o700));
    let shared = services
        .iter()
        .filter_map(|s| s.shared_data.as_deref().map(|name| (name, s.uid, 0o755)));
    for (name, uid, mode) in private.chain(shared) {
        let path = format!("/data/{name}");
        if let Err(e) = Linux.create_directory(&path, uid, SERVICE_GROUP, mode) {
            println!("[ERROR] Cannot create {path}: {e}");
        }
    }
    for path in program_directories(services) {
        if let Err(e) = Linux.allow_programs(&path) {
            println!("[ERROR] Cannot allow programs in {path}: {e}");
        }
    }
}
