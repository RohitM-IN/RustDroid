//! Writes log records to the console, stamped with the caller the kernel reports.

#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    use rd_interfaces::log::{NAME, Write};
    use rd_ipc_core::dispatch;
    use rd_system_services::sanitize;

    rd_service::publish(NAME, |peer, request| {
        dispatch::<Write>(request, |(level, message)| {
            println!(
                "[LOG] {level:?} pid={} uid={}: {}",
                peer.pid,
                peer.uid,
                sanitize(&message)
            );
            Ok(())
        })
    })
}

#[cfg(not(target_os = "linux"))]
fn main() {}
