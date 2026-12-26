//! Example service: registers `rustdroid.hello` and answers greetings.

#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    use rd_common::{OS_NAME, OS_VERSION};
    use rd_interfaces::hello::{Greet, NAME};
    use rd_ipc_core::dispatch;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::{process, thread, time::Duration};

    // `--exit-after N` exits after N calls, to exercise supervision.
    let args: Vec<String> = std::env::args().collect();
    let limit: Option<u64> = args
        .windows(2)
        .find(|pair| pair[0] == "--exit-after")
        .and_then(|pair| pair[1].parse().ok());
    let calls = AtomicU64::new(0);

    println!("[SERVICE] {OS_NAME} {OS_VERSION} hello service started");
    rd_service::publish(NAME, move |_, request| {
        dispatch::<Greet>(request, |who| {
            let count = calls.fetch_add(1, Ordering::Relaxed) + 1;
            if limit == Some(count) {
                // Leave time for the reply before exiting.
                thread::spawn(|| {
                    thread::sleep(Duration::from_millis(200));
                    println!("[SERVICE] Exiting intentionally for testing");
                    process::exit(0);
                });
            }
            Ok(format!("hello, {who}"))
        })
    })
}

#[cfg(not(target_os = "linux"))]
fn main() {}
