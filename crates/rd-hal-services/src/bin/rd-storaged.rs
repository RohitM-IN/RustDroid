//! Storage service: reports space on the system's volumes.

#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    use rd_hal::StorageHal;
    use rd_hal_linux::Statvfs;
    use rd_interfaces::storage::{NAME, Volumes};
    use rd_ipc_core::dispatch;

    rd_service::publish(NAME, |_, request| {
        dispatch::<Volumes>(request, |()| {
            Ok(["/", "/data"]
                .iter()
                .filter_map(|mount| Statvfs.volume(mount).ok())
                .collect())
        })
    })
}

#[cfg(not(target_os = "linux"))]
fn main() {}
