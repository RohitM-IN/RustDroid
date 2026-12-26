//! Network service: lists interfaces. It does not configure them yet.

#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    use rd_hal::NetworkHal;
    use rd_hal_linux::SysfsNetwork;
    use rd_hal_services::{allow, hardware_error};
    use rd_interfaces::network::{Interfaces, NAME};
    use rd_interfaces::permissions::NETWORK_STATE;
    use rd_ipc_core::dispatch;

    let network = SysfsNetwork::default();
    rd_service::publish_to_apps(NAME, move |peer, request, _| {
        allow(peer.uid, NETWORK_STATE)?;
        dispatch::<Interfaces>(request, |()| network.interfaces().map_err(hardware_error))
    })
}

#[cfg(not(target_os = "linux"))]
fn main() {}
