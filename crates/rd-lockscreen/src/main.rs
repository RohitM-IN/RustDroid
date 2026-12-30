//! The lock screen service: it covers the screen, the system's bars included, until swiped up
//! and, if a PIN is set, until that is typed.

// Only the unit tests use these outside Linux.
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

mod pin;
#[cfg(target_os = "linux")]
mod ripple;
#[cfg(target_os = "linux")]
mod screen;
#[cfg(target_os = "linux")]
mod view;

#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    use rd_interfaces::ids;
    use rd_interfaces::lock::{Lock, NAME, Secured, SetPin};
    use rd_ipc_core::{CallError, Method, dispatch};
    use std::sync::{Arc, Mutex, PoisonError, mpsc};
    use std::time::Instant;

    let pin = Arc::new(Mutex::new(pin::Pin::open("/data/rd-lockscreen/pin")?));
    let (ask, asked) = mpsc::channel();
    let served_pin = Arc::clone(&pin);
    std::thread::spawn(move || {
        // Only the system is answered.
        let served = rd_service::publish(NAME, move |peer, request| {
            let pin = || served_pin.lock().unwrap_or_else(PoisonError::into_inner);
            match request.method {
                Secured::ID => dispatch::<Secured>(request, |()| Ok(pin().set_up())),
                SetPin::ID => dispatch::<SetPin>(request, |(present, new)| {
                    if ![0, ids::SETTINGS].contains(&peer.uid) {
                        return Err(CallError::PermissionDenied);
                    }
                    pin()
                        .change(&present, &new, Instant::now())
                        .map_err(|e| CallError::Failed(format!("PIN not changed: {e}")))
                }),
                _ => dispatch::<Lock>(request, |()| {
                    // The other end lives as long as the program.
                    let _ = ask.send(());
                    Ok(())
                }),
            }
        });
        println!("[LOCK] cannot serve: {served:?}");
        std::process::exit(1);
    });

    // The device starts locked, and stays so if the screen has to be made again.
    let mut locked = true;
    rd_ui::keep_running("LOCK", || -> Result<_, rd_service::Error> {
        loop {
            if !locked {
                if asked.recv().is_err() {
                    std::process::exit(1);
                }
                locked = true;
            }
            screen::show(&pin)?;
            locked = false;
            // Asked again while already up.
            while asked.try_recv().is_ok() {}
        }
    })
}

#[cfg(not(target_os = "linux"))]
fn main() {}
