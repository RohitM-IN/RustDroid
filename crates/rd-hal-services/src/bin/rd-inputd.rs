//! Input service. Key presses are sensitive, so only system services may read them.

#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    use rd_hal::InputHal;
    use rd_hal_linux::Evdev;
    use rd_hal_services::KeyLog;
    use rd_interfaces::input::{NAME, Since};
    use rd_ipc_core::{CallError, dispatch};
    use rd_system_services::require_system;
    use std::sync::{Arc, Mutex};

    let sources = Evdev::default().open_all()?;
    if sources.is_empty() {
        // Exiting makes init grant the devices again before the next attempt.
        return Err(std::io::Error::other("no readable input device"));
    }
    let log = Arc::new(Mutex::new(KeyLog::default()));
    for mut source in sources {
        println!("[INPUT] Reading {}", source.name());
        let log = Arc::clone(&log);
        std::thread::spawn(move || {
            loop {
                match source.next_key() {
                    Ok(key) => match log.lock() {
                        Ok(mut log) => log.push(source.name(), key.code, key.value),
                        Err(_) => return,
                    },
                    Err(e) => {
                        println!("[INPUT] Lost {}: {e}", source.name());
                        return;
                    }
                }
            }
        });
    }

    let own_uid = nix::unistd::getuid().as_raw();
    rd_service::publish(NAME, move |peer, request| {
        dispatch::<Since>(request, |after| {
            require_system(peer.uid, own_uid)?;
            let log = log
                .lock()
                .map_err(|_| CallError::Failed("poisoned".into()))?;
            Ok(log.since(after))
        })
    })
}

#[cfg(not(target_os = "linux"))]
fn main() {}
