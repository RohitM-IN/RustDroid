//! Network service: lists interfaces. It does not configure them yet.

#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    use rd_hal::NetworkHal;
    use rd_hal_linux::SysfsNetwork;
    use rd_hal_services::hardware_error;
    use rd_interfaces::network::{Interfaces, NAME};
    use rd_ipc_core::dispatch;

    let network = SysfsNetwork::default();
    rd_service::publish(NAME, move |_, request| {
        dispatch::<Interfaces>(request, |()| network.interfaces().map_err(hardware_error))
    })
}

#[cfg(not(target_os = "linux"))]
fn main() {}
