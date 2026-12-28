//! Network service: keeps the wired interface configured, and lists interfaces.
//!
//! Init starts it as root with the user and group to become, `rd-netd UID GID`, so that it can
//! keep the right to configure the network and nothing else.

#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    use rd_hal::NetworkHal;
    use rd_hal_linux::SysfsNetwork;
    use rd_hal_services::{Current, allow, hardware_error, keep_connected, keep_network};
    use rd_interfaces::network::{Interfaces, NAME};
    use rd_interfaces::permissions::NETWORK_STATE;
    use rd_ipc_core::dispatch;
    use std::sync::PoisonError;

    /// The interface QEMU's network card appears as.
    const WIRED: &str = "eth0";

    let ids: Vec<u32> = std::env::args()
        .skip(1)
        .filter_map(|a| a.parse().ok())
        .collect();
    let [uid, gid] = ids[..] else {
        return Err(std::io::Error::other("usage: rd-netd UID GID"));
    };
    keep_network(uid, gid)?;

    let current = Current::default();
    keep_connected(WIRED, current.clone());

    let network = SysfsNetwork::default();
    rd_service::publish_to_apps(NAME, move |peer, request, _| {
        allow(peer.uid, NETWORK_STATE)?;
        dispatch::<Interfaces>(request, |()| {
            let mut found = network.interfaces().map_err(hardware_error)?;
            let lease = current.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(wired) = found.iter_mut().find(|i| i.name == WIRED) {
                wired.address = lease.as_ref().map(|l| l.address.to_string());
            }
            Ok(found)
        })
    })
}

#[cfg(not(target_os = "linux"))]
fn main() {}
