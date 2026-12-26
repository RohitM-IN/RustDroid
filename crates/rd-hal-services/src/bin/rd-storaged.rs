//! Storage service: reports space on the system's volumes.

#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    use rd_hal::StorageHal;
    use rd_hal_linux::Statvfs;
    use rd_hal_services::allow;
    use rd_interfaces::permissions::STORAGE_INFO;
    use rd_interfaces::storage::{NAME, Volumes};
    use rd_ipc_core::dispatch;

    rd_service::publish_to_apps(NAME, |peer, request, _| {
        allow(peer.uid, STORAGE_INFO)?;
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
