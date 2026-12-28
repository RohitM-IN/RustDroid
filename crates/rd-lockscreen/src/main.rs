//! The lock screen service: it covers the screen, the system's bars included, until swiped up.

#[cfg(target_os = "linux")]
mod ripple;
#[cfg(target_os = "linux")]
mod screen;
#[cfg(target_os = "linux")]
mod view;

#[cfg(target_os = "linux")]
fn main() {
    use rd_interfaces::lock::{Lock, NAME};
    use rd_ipc_core::dispatch;
    use std::sync::mpsc;

    let (ask, asked) = mpsc::channel();
    std::thread::spawn(move || {
        // It answers the one method there is, and only the system.
        let served = rd_service::publish(NAME, move |_, request| {
            dispatch::<Lock>(request, |()| {
                // The other end lives as long as the program.
                let _ = ask.send(());
                Ok(())
            })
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
            screen::show()?;
            locked = false;
            // Asked again while already up.
            while asked.try_recv().is_ok() {}
        }
    })
}

#[cfg(not(target_os = "linux"))]
fn main() {}
