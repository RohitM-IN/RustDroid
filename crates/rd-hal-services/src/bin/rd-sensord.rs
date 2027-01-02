//! Sensor service: reports what the sensors measure, or a recording where there are none.

#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    use rd_hal::SensorHal;
    use rd_hal_linux::Iio;
    use rd_hal_services::{hardware_error, recording};
    use rd_interfaces::sensors::{NAME, Read, Readings};
    use rd_ipc_core::dispatch;
    use std::time::Instant;

    let sensors = Iio::default();
    let started = Instant::now();
    rd_service::publish_to_apps(NAME, move |_, request, _| {
        dispatch::<Read>(request, |()| {
            let found = sensors.read().map_err(hardware_error)?;
            let recorded = found.is_empty();
            let readings = if recorded {
                recording::at(started.elapsed().as_millis())
            } else {
                found
            };
            Ok(Readings { readings, recorded })
        })
    })
}

#[cfg(not(target_os = "linux"))]
fn main() {}
