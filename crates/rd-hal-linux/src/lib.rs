//! Linux implementations of the hardware interfaces, using sysfs and device files.
//! The sysfs and `/dev` roots are parameters, so that tests can supply their own.
#![cfg(target_os = "linux")]

mod audio;
mod iio;
mod input;
mod kms;
pub mod netlink;
mod power;

pub use audio::AlsaAudio;
pub use iio::Iio;
pub use input::Evdev;
pub use kms::{Kms, compose};
pub use power::SysfsPower;

use nix::sys::statvfs::statvfs;
use rd_hal::{NetworkHal, StorageHal};
use rd_interfaces::network::Interface;
use rd_interfaces::storage::Volume;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

fn attribute(path: PathBuf) -> io::Result<String> {
    Ok(fs::read_to_string(path)?.trim().to_owned())
}

fn invalid(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what)
}

pub struct Statvfs;

impl StorageHal for Statvfs {
    fn volume(&self, mount_point: &str) -> io::Result<Volume> {
        let stats = statvfs(Path::new(mount_point))?;
        let unit = stats.fragment_size();
        Ok(Volume {
            mount_point: mount_point.into(),
            total_bytes: stats.blocks().saturating_mul(unit),
            available_bytes: stats.blocks_available().saturating_mul(unit),
        })
    }
}

/// Hardware types (`ARPHRD_*`) that carry no network anyone can join: tunnels the kernel makes
/// by itself, such as `sit0`, and the radio monitor of the simulated Wi-Fi, `hwsim0`.
const NOT_NETWORKS: [u32; 6] = [768, 769, 776, 778, 803, 823];

pub struct SysfsNetwork {
    pub sysfs: PathBuf,
}

impl Default for SysfsNetwork {
    fn default() -> Self {
        Self {
            sysfs: "/sys/class/net".into(),
        }
    }
}

impl NetworkHal for SysfsNetwork {
    fn interfaces(&self) -> io::Result<Vec<Interface>> {
        /// `IFF_UP`: the interface is administratively enabled.
        const UP: u32 = 1;
        let mut interfaces = Vec::new();
        for entry in fs::read_dir(&self.sysfs)? {
            let entry = entry?;
            let path = entry.path();
            // An interface can vanish while being read; leave it out.
            let (Ok(mac), Ok(mtu), Ok(flags)) = (
                attribute(path.join("address")),
                attribute(path.join("mtu")),
                attribute(path.join("flags")),
            ) else {
                continue;
            };
            let kind = attribute(path.join("type"))
                .ok()
                .and_then(|k| k.parse().ok());
            if kind.is_some_and(|kind| NOT_NETWORKS.contains(&kind)) {
                continue;
            }
            let flags = u32::from_str_radix(flags.trim_start_matches("0x"), 16).unwrap_or(0);
            interfaces.push(Interface {
                name: entry.file_name().to_string_lossy().into_owned(),
                mac,
                mtu: mtu.parse().map_err(|_| invalid("mtu"))?,
                up: flags & UP != 0,
                // Known to whoever configured it.
                address: None,
            });
        }
        interfaces.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(interfaces)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn directory(name: &str, files: &[(&str, &str)]) -> PathBuf {
        let root = std::env::temp_dir().join(format!("rd-hal-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for (path, contents) in files {
            let path = root.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, contents).unwrap();
        }
        root
    }

    #[test]
    fn network_interfaces_are_read_from_sysfs() {
        let root = directory(
            "net",
            &[
                ("lo/address", "00:00:00:00:00:00\n"),
                ("lo/mtu", "65536\n"),
                ("lo/flags", "0x9\n"),
                ("gone/mtu", "1\n"),
                ("sit0/address", "00:00:00:00\n"),
                ("sit0/mtu", "1480\n"),
                ("sit0/flags", "0x80\n"),
                ("sit0/type", "776\n"),
            ],
        );
        let found = SysfsNetwork { sysfs: root }.interfaces().unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(
            (found[0].name.as_str(), found[0].mtu, found[0].up),
            ("lo", 65536, true)
        );
    }
}
