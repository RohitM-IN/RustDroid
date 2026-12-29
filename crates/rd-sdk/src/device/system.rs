//! What the device is.

use super::Device;
use crate::System;
use rd_common::{OS_NAME, OS_VERSION};
use std::time::Duration;

impl Device {
    pub fn system(&mut self) -> System {
        let info = rustix::system::sysinfo();
        let name = rustix::system::uname();
        let unit = u64::from(info.mem_unit);
        System {
            os: format!("{OS_NAME} {OS_VERSION}"),
            kernel: name.release().to_string_lossy().into_owned(),
            arch: std::env::consts::ARCH.into(),
            processors: std::thread::available_parallelism().map_or(1, |n| n.get()),
            memory_total: info.totalram as u64 * unit,
            memory_free: info.freeram as u64 * unit,
            uptime: Duration::from_secs(info.uptime as u64),
        }
    }
}
