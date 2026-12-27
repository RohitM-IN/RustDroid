//! Tells the host whether this boot succeeded.

// Only the unit tests use these outside Linux.
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

mod watch;

#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    use rd_interfaces::boot::{FAILED, STARTED, SUCCESS};
    use rd_interfaces::{manager, window};
    use std::time::{Duration, Instant};

    /// Long enough for an emulated processor.
    const LIMIT: Duration = Duration::from_secs(180);

    fn seen() -> Option<Vec<String>> {
        let ready = rd_service::connect(window::NAME)
            .ok()?
            .invoke::<window::Ready>(&())
            .ok()?;
        if !ready {
            return None;
        }
        rd_service::manager()
            .ok()?
            .invoke::<manager::List>(&())
            .ok()
    }

    let mut host = port::open()?;
    port::send(&mut host, STARTED)?;
    let started = Instant::now();
    let mut watch = watch::Watch::default();
    loop {
        if watch.observe(seen(), Instant::now()) {
            println!("[BOOT] Successful");
            port::send(&mut host, SUCCESS)?;
            break;
        }
        if started.elapsed() >= LIMIT {
            println!("[BOOT] Failed: not everything started");
            port::send(&mut host, FAILED)?;
            break;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    // Init starts a service again if it ends.
    loop {
        std::thread::park();
    }
}

/// The serial port to the host.
#[cfg(target_os = "linux")]
mod port {
    use rd_interfaces::boot::DEVICE;
    use std::fs::File;
    use std::io::{self, Write};
    use std::path::Path;

    /// `None` on a machine without the port. An error ends the service, and init grants the
    /// device again before the next attempt.
    pub fn open() -> io::Result<Option<File>> {
        if !Path::new(DEVICE).exists() {
            return Ok(None);
        }
        File::options().write(true).open(DEVICE).map(Some)
    }

    pub fn send(port: &mut Option<File>, line: &str) -> io::Result<()> {
        match port {
            Some(port) => port.write_all(format!("{line}\n").as_bytes()),
            None => Ok(()),
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn main() {}
