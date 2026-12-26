//! Linux implementations of the hardware interfaces, using sysfs and device files.
//! The sysfs and `/dev` roots are parameters, so that tests can supply their own.
#![cfg(target_os = "linux")]

use nix::sys::statvfs::statvfs;
use rd_hal::{DisplayHal, InputHal, Key, KeySource, NetworkHal, StorageHal};
use rd_interfaces::display::DisplayInfo;
use rd_interfaces::network::Interface;
use rd_interfaces::storage::Volume;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

fn attribute(path: PathBuf) -> io::Result<String> {
    Ok(fs::read_to_string(path)?.trim().to_owned())
}

fn invalid(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what)
}

/// The legacy framebuffer device, which needs no `ioctl` to draw on.
pub struct Framebuffer {
    pub device: PathBuf,
    pub sysfs: PathBuf,
}

impl Default for Framebuffer {
    fn default() -> Self {
        Self {
            device: "/dev/fb0".into(),
            sysfs: "/sys/class/graphics/fb0".into(),
        }
    }
}

impl DisplayHal for Framebuffer {
    fn info(&self) -> io::Result<DisplayInfo> {
        let number = |text: &str| text.parse::<u32>().map_err(|_| invalid("framebuffer size"));
        let size = attribute(self.sysfs.join("virtual_size"))?;
        let (width, height) = size
            .split_once(',')
            .ok_or_else(|| invalid("virtual_size"))?;
        let info = DisplayInfo {
            width: number(width)?,
            height: number(height)?,
            bits_per_pixel: number(&attribute(self.sysfs.join("bits_per_pixel"))?)?,
            stride: number(&attribute(self.sysfs.join("stride"))?)?,
        };
        // Bounds the buffer `fill` allocates.
        if info.width > 8192 || info.height > 8192 || info.stride > 8192 * 4 {
            return Err(invalid("implausible framebuffer size"));
        }
        Ok(info)
    }

    fn fill(&self, rgb: u32) -> io::Result<()> {
        let info = self.info()?;
        if info.bits_per_pixel != 32 || info.stride < info.width * 4 {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "not a 32 bpp screen",
            ));
        }
        // XRGB8888, little-endian.
        let mut row = rgb.to_le_bytes().repeat(info.width as usize);
        row.resize(info.stride as usize, 0);
        let mut screen = OpenOptions::new().write(true).open(&self.device)?;
        screen.write_all(&row.repeat(info.height as usize))
    }
}

/// `struct input_event` on 64-bit Linux: a 16 byte timestamp, type, code and value.
const EVENT_LEN: usize = 24;
const EV_KEY: u16 = 1;

fn decode_key(event: &[u8; EVENT_LEN]) -> Option<Key> {
    let kind = u16::from_ne_bytes([event[16], event[17]]);
    (kind == EV_KEY).then(|| Key {
        code: u16::from_ne_bytes([event[18], event[19]]),
        value: i32::from_ne_bytes([event[20], event[21], event[22], event[23]]),
    })
}

pub struct Evdev {
    pub devices: PathBuf,
    pub sysfs: PathBuf,
}

impl Default for Evdev {
    fn default() -> Self {
        Self {
            devices: "/dev/input".into(),
            sysfs: "/sys/class/input".into(),
        }
    }
}

struct EvdevSource {
    name: String,
    file: File,
}

impl KeySource for EvdevSource {
    fn name(&self) -> &str {
        &self.name
    }

    fn next_key(&mut self) -> io::Result<Key> {
        let mut event = [0; EVENT_LEN];
        loop {
            self.file.read_exact(&mut event)?;
            if let Some(key) = decode_key(&event) {
                return Ok(key);
            }
        }
    }
}

impl InputHal for Evdev {
    fn open_all(&self) -> io::Result<Vec<Box<dyn KeySource>>> {
        let mut sources: Vec<Box<dyn KeySource>> = Vec::new();
        for entry in fs::read_dir(&self.devices)? {
            let file_name = entry?.file_name();
            if !file_name.to_string_lossy().starts_with("event") {
                continue;
            }
            let Ok(file) = File::open(self.devices.join(&file_name)) else {
                continue;
            };
            let name = attribute(self.sysfs.join(&file_name).join("device/name"))
                .unwrap_or_else(|_| file_name.to_string_lossy().into_owned());
            sources.push(Box::new(EvdevSource { name, file }));
        }
        Ok(sources)
    }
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
            let flags = u32::from_str_radix(flags.trim_start_matches("0x"), 16).unwrap_or(0);
            interfaces.push(Interface {
                name: entry.file_name().to_string_lossy().into_owned(),
                mac,
                mtu: mtu.parse().map_err(|_| invalid("mtu"))?,
                up: flags & UP != 0,
            });
        }
        interfaces.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(interfaces)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn directory(name: &str, files: &[(&str, &str)]) -> PathBuf {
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
    fn framebuffer_is_filled_row_by_row() {
        let root = directory(
            "fb",
            &[
                ("virtual_size", "2,2\n"),
                ("bits_per_pixel", "32\n"),
                ("stride", "12\n"),
                ("fb", ""),
            ],
        );
        let screen = Framebuffer {
            device: root.join("fb"),
            sysfs: root,
        };
        screen.fill(0x0011_2233).unwrap();
        let row = [0x33, 0x22, 0x11, 0, 0x33, 0x22, 0x11, 0, 0, 0, 0, 0];
        assert_eq!(fs::read(&screen.device).unwrap(), row.repeat(2));
    }

    #[test]
    fn only_key_events_are_decoded() {
        let mut event = [0; EVENT_LEN];
        event[16..18].copy_from_slice(&EV_KEY.to_ne_bytes());
        event[18..20].copy_from_slice(&30u16.to_ne_bytes());
        event[20..].copy_from_slice(&1i32.to_ne_bytes());
        assert_eq!(decode_key(&event), Some(Key { code: 30, value: 1 }));
        event[16..18].copy_from_slice(&0u16.to_ne_bytes());
        assert_eq!(decode_key(&event), None);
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
