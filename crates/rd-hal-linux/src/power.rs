//! The battery, from `/sys/class/power_supply`.

use crate::attribute;
use rd_hal::PowerHal;
use rd_interfaces::power::Battery;
use std::fs;
use std::io;
use std::path::PathBuf;

pub struct SysfsPower {
    pub sysfs: PathBuf,
}

impl Default for SysfsPower {
    fn default() -> Self {
        Self {
            sysfs: "/sys/class/power_supply".into(),
        }
    }
}

impl PowerHal for SysfsPower {
    fn battery(&self) -> io::Result<Option<Battery>> {
        let supplies = match fs::read_dir(&self.sysfs) {
            Ok(found) => found,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e),
        };
        let (mut battery, mut online) = (None, false);
        for supply in supplies {
            let path = supply?.path();
            let Ok(kind) = attribute(path.join("type")) else {
                continue;
            };
            if kind != "Battery" {
                online |= attribute(path.join("online")).is_ok_and(|on| on == "1");
                continue;
            }
            let Ok(Ok(percent)) = attribute(path.join("capacity")).map(|c| c.parse::<u8>()) else {
                continue;
            };
            let status = attribute(path.join("status")).unwrap_or_default();
            battery = Some(Battery {
                percent: percent.min(100),
                charging: status == "Charging",
                plugged: status == "Full" || status == "Charging",
            });
        }
        Ok(battery.map(|b| Battery {
            plugged: b.plugged || online,
            ..b
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::directory;

    #[test]
    fn the_battery_and_the_charger_are_read_from_sysfs() {
        let sysfs = directory(
            "power",
            &[
                ("AC/type", "Mains\n"),
                ("AC/online", "1\n"),
                ("BAT0/type", "Battery\n"),
                ("BAT0/capacity", "73\n"),
                ("BAT0/status", "Not charging\n"),
            ],
        );
        let found = SysfsPower { sysfs }.battery().unwrap().unwrap();
        assert_eq!(
            (found.percent, found.charging, found.plugged),
            (73, false, true)
        );
    }
}
