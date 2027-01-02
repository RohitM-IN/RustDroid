//! The steps of starting up, in the order `run` takes them.

use crate::config::{self, ServiceSpec};
use crate::supervisor::SERVICE_GROUP;
use rd_common::{OS_NAME, OS_VERSION};
use rd_interfaces::boot::{DEBUG_DEVICE, DEBUG_PORT, DEVICE, PORT};
use rd_interfaces::ids;
use rd_platform_api::Platform;
use rd_platform_linux::Linux;
use signal_hook::consts::{SIGINT, SIGTERM, SIGUSR1, SIGUSR2};
use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::AtomicUsize;
use std::thread;
use std::time::Duration;

const SERVICES: &str = "/etc/rustdroid/services";
/// The first virtio disk.
const DATA_DEVICE: &str = "/dev/vda";
/// The second, standing in for a memory card.
const CARD_DEVICE: &str = "/dev/vdb";
/// The serial number of the disk holding the web browser, wherever it is among the disks.
const BROWSER_DISK: &str = "rd-browser";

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

/// Sets up the pretend access point, if the machine was started with simulated Wi-Fi.
pub fn start_wifi_router() {
    let asked = fs::read_to_string("/proc/cmdline")
        .is_ok_and(|line| line.split_whitespace().any(|word| word == "rd.wifi=1"));
    if !asked {
        return;
    }
    match Command::new("/bin/sh")
        .arg("/etc/rustdroid/wifi-ap.sh")
        .status()
    {
        Ok(status) if status.success() => println!("[BOOT] Simulated Wi-Fi router started"),
        Ok(status) => println!("[ERROR] Simulated Wi-Fi router failed: {status}"),
        Err(e) => println!("[ERROR] Cannot start the simulated Wi-Fi router: {e}"),
    }
}

/// Where services put their sockets. Sticky, so that one cannot remove another's.
pub fn create_runtime_directory() {
    if let Err(e) = Linux.create_directory("/run/rd", 0, SERVICE_GROUP, 0o1775) {
        println!("[ERROR] Cannot create the runtime directory: {e}");
    }
}

/// Links the serial ports to the host, if the machine has any, to where the services that use
/// them look.
pub fn link_ports() {
    // Ports appear a moment after their device, so a machine that has one is waited for.
    let has_serial = fs::read_dir("/sys/bus/virtio/drivers/virtio_console").is_ok_and(|bound| {
        let mut names = bound.flatten().map(|entry| entry.file_name());
        names.any(|name| name.to_string_lossy().starts_with("virtio"))
    });
    for _ in 0..if has_serial { 100 } else { 0 } {
        let ports: Vec<_> = fs::read_dir("/sys/class/virtio-ports")
            .into_iter()
            .flatten()
            .flatten()
            .map(|port| {
                let name = fs::read_to_string(port.path().join("name")).unwrap_or_default();
                (name.trim().to_owned(), port.file_name())
            })
            .collect();
        // The ports of one device are named together: the boot's is in every machine with any.
        if ports.iter().any(|(name, _)| name == PORT) {
            let links = [(PORT, DEVICE), (DEBUG_PORT, DEBUG_DEVICE)];
            for (wanted, link) in links {
                if let Some((_, node)) = ports.iter().find(|(name, _)| name == wanted)
                    && let Err(e) = symlink(Path::new("/dev").join(node), link)
                {
                    println!("[ERROR] Cannot link the port to the host: {e}");
                }
            }
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
}

/// The virtio disk with this serial number.
fn disk(serial: &str) -> Option<String> {
    let found = fs::read_dir("/sys/block").ok()?.flatten().find(|disk| {
        fs::read_to_string(disk.path().join("serial")).is_ok_and(|found| found.trim() == serial)
    })?;
    Some(format!("/dev/{}", found.file_name().to_string_lossy()))
}

/// Mounts the web browser at `/opt/browser`, if the machine has it. Says whether it did.
pub fn mount_browser() -> bool {
    let Some(device) = disk(BROWSER_DISK) else {
        return false;
    };
    match Linux.mount_system(&device, "/opt/browser") {
        Ok(()) => {
            println!("[BOOT] Browser mounted");
            true
        }
        Err(e) => {
            println!("[ERROR] Cannot mount the browser: {e}");
            false
        }
    }
}

/// Mounts the SD card at `/sdcard`, if there is one. Says whether it did.
pub fn mount_card() -> bool {
    // Without a card, the next disk takes its name.
    if disk(BROWSER_DISK).as_deref() == Some(CARD_DEVICE) {
        return false;
    }
    // Owned by the index service, which so reads it without being able to share it.
    match Linux.mount_card(CARD_DEVICE, "/sdcard", ids::INDEX, ids::SHARED_FILES) {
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
    // Readable by all, like the shared ones, but holding only data.
    let published = services
        .iter()
        .filter_map(|s| s.published.as_deref().map(|name| (name, s.uid, 0o755)));
    for (name, uid, mode) in private.chain(shared).chain(published) {
        let path = format!("/data/{name}");
        if let Err(e) = Linux.create_directory(&path, uid, SERVICE_GROUP, mode) {
            println!("[ERROR] Cannot create {path}: {e}");
        }
    }
    // What applications share: theirs through the group, and the index service's to watch.
    let shared = "/data/shared";
    if let Err(e) = Linux.create_directory(shared, ids::INDEX, ids::SHARED_FILES, 0o2770) {
        println!("[ERROR] Cannot create {shared}: {e}");
    }
    for path in program_directories(services) {
        if let Err(e) = Linux.allow_programs(&path) {
            println!("[ERROR] Cannot allow programs in {path}: {e}");
        }
    }
}
