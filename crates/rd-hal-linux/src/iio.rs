//! Sensors, from the kernel's industrial I/O devices in `/sys/bus/iio/devices`.

use crate::attribute;
use rd_hal::SensorHal;
use rd_interfaces::sensors::{Kind, Reading, proximity};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub struct Iio {
    pub sysfs: PathBuf,
}

impl Default for Iio {
    fn default() -> Self {
        Self {
            sysfs: "/sys/bus/iio/devices".into(),
        }
    }
}

fn number(device: &Path, name: &str) -> Option<f64> {
    attribute(device.join(name)).ok()?.parse().ok()
}

/// A channel in thousandths of its unit: the raw figure, shifted and scaled as the device says.
fn channel(device: &Path, name: &str, common: &str) -> Option<i32> {
    let extra = |what: &str| {
        number(device, &format!("{name}_{what}"))
            .or_else(|| number(device, &format!("{common}_{what}")))
    };
    let value = match number(device, &format!("{name}_input")) {
        Some(value) => value,
        None => {
            let raw = number(device, &format!("{name}_raw"))?;
            (raw + extra("offset").unwrap_or(0.0)) * extra("scale").unwrap_or(1.0)
        }
    };
    // Saturates, so that a wild figure cannot wrap round.
    Some((value * 1000.0).round() as i32)
}

impl SensorHal for Iio {
    fn read(&self) -> io::Result<Vec<Reading>> {
        let devices = match fs::read_dir(&self.sysfs) {
            Ok(found) => found,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e),
        };
        let mut readings = Vec::new();
        for device in devices {
            let path = device?.path();
            let axes: Option<Vec<i32>> = ["x", "y", "z"]
                .iter()
                .map(|axis| channel(&path, &format!("in_accel_{axis}"), "in_accel"))
                .collect();
            if let Some(values) = axes {
                readings.push(Reading {
                    kind: Kind::Accelerometer,
                    values,
                });
            }
            if let Some(light) = channel(&path, "in_illuminance", "in_illuminance") {
                readings.push(Reading {
                    kind: Kind::Light,
                    values: vec![light],
                });
            }
            // The figure grows as something comes nearer, by a measure of the chip's own, so
            // it says something only where the device gives the level that counts as near.
            let raw = number(&path, "in_proximity_raw");
            if let Some((raw, level)) = raw.zip(number(&path, "in_proximity_nearlevel")) {
                readings.push(Reading {
                    kind: Kind::Proximity,
                    values: vec![proximity(raw >= level)],
                });
            }
        }
        Ok(readings)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::directory;

    #[test]
    fn raw_figures_are_scaled() {
        let sysfs = directory(
            "iio",
            &[
                ("iio:device0/in_accel_x_raw", "0\n"),
                ("iio:device0/in_accel_y_raw", "-2\n"),
                ("iio:device0/in_accel_z_raw", "100\n"),
                ("iio:device0/in_accel_scale", "0.1\n"),
                ("iio:device1/in_illuminance_input", "250\n"),
                ("iio:device2/in_proximity_raw", "900\n"),
                ("iio:device2/in_proximity_nearlevel", "500\n"),
            ],
        );
        let mut found = Iio { sysfs }.read().unwrap();
        found.sort_by_key(|r| (r.values.len(), r.kind != Kind::Light));
        assert_eq!(found[0].values, [250_000]);
        assert_eq!(found[1].values, [proximity(true)]);
        assert_eq!(found[2].values, [0, -200, 10_000]);
    }
}
