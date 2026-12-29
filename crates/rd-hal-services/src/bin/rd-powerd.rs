//! Power service: reports the battery.

#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    use rd_hal::PowerHal;
    use rd_hal_linux::SysfsPower;
    use rd_hal_services::hardware_error;
    use rd_interfaces::power::{NAME, Status};
    use rd_ipc_core::dispatch;

    let power = SysfsPower::default();
    rd_service::publish_to_apps(NAME, move |_, request, _| {
        dispatch::<Status>(request, |()| power.battery().map_err(hardware_error))
    })
}

#[cfg(not(target_os = "linux"))]
fn main() {}
