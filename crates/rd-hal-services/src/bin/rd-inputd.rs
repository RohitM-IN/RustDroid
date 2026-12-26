//! Input service. Key presses are sensitive, so only system services may read them.

#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    use rd_hal::{InputEvent, InputHal};
    use rd_hal_linux::Evdev;
    use rd_hal_services::InputLog;
    use rd_interfaces::input::{AwaitPointer, NAME, Since};
    use rd_ipc_core::{CallError, Method, dispatch};
    use rd_system_services::require_system;
    use std::sync::{Arc, Condvar, Mutex};
    use std::time::Duration;

    let sources = Evdev::default().open_all()?;
    if sources.is_empty() {
        // Exiting makes init grant the devices again before the next attempt.
        return Err(std::io::Error::other("no readable input device"));
    }
    // The condition signals pointer movement.
    let shared = Arc::new((Mutex::new(InputLog::default()), Condvar::new()));
    for mut source in sources {
        println!("[INPUT] Reading {}", source.name());
        let shared = Arc::clone(&shared);
        std::thread::spawn(move || {
            let (log, moved) = &*shared;
            loop {
                let events = match source.next_events() {
                    Ok(events) => events,
                    Err(e) => {
                        println!("[INPUT] Lost {}: {e}", source.name());
                        return;
                    }
                };
                let Ok(mut log) = log.lock() else { return };
                for event in events {
                    match event {
                        InputEvent::Key { code, value } => log.push(source.name(), code, value),
                        InputEvent::Pointer { x, y } => {
                            log.move_pointer(x, y);
                            moved.notify_all();
                        }
                    }
                }
            }
        });
    }

    let own_uid = nix::unistd::getuid().as_raw();
    rd_service::publish(NAME, move |peer, request| {
        require_system(peer.uid, own_uid)?;
        let (log, moved) = &*shared;
        let poisoned = || CallError::Failed("poisoned".into());
        let log = log.lock().map_err(|_| poisoned())?;
        match request.method {
            AwaitPointer::ID => dispatch::<AwaitPointer>(request, |after| {
                // Shorter than the client's timeout.
                let (log, _) = moved
                    .wait_timeout_while(log, Duration::from_secs(1), |log| {
                        log.pointer_after(after).is_none()
                    })
                    .map_err(|_| poisoned())?;
                Ok(log.pointer_after(after))
            }),
            _ => dispatch::<Since>(request, |after| Ok(log.since(after))),
        }
    })
}

#[cfg(not(target_os = "linux"))]
fn main() {}
