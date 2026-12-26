//! Display service.

#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    use rd_hal::DisplayHal;
    use rd_hal_linux::Kms;
    use rd_hal_services::hardware_error;
    use rd_interfaces::display::{Fill, Info, NAME};
    use rd_ipc_core::{Method, dispatch};
    use rd_system_services::require_system;

    // Failing exits, and init grants the device again before the next attempt.
    let screen = Kms::open(Kms::DEVICE)?;
    let own_uid = nix::unistd::getuid().as_raw();
    rd_service::publish(NAME, move |peer, request| match request.method {
        Fill::ID => dispatch::<Fill>(request, |rgb| {
            require_system(peer.uid, own_uid)?;
            screen.fill(rgb).map_err(hardware_error)
        }),
        _ => dispatch::<Info>(request, |()| screen.info().map_err(hardware_error)),
    })
}

#[cfg(not(target_os = "linux"))]
fn main() {}
