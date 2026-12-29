//! A device's directory. Slots and state are written aside and renamed into place.

use crate::state::{Slot, State};
use rd_rom::Rom;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

const STATE: &str = "device.toml";
/// The data disk as it was before a new system was first booted.
const COPY: &str = "data-before.img";
/// What QEMU here can run.
const PROFILE: (&str, &str) = ("qemu-x86_64", "x86_64");

pub struct Device {
    directory: PathBuf,
    pub state: State,
    /// Held while the device is in use.
    _lock: File,
}

fn invalid(why: impl Into<String>) -> io::Error {
    io::Error::other(why.into())
}

/// A name is one directory, and nothing outside the devices directory.
fn plain(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with(['.', '-'])
        && name.len() <= 40
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}

fn write_through(path: &Path, contents: &[u8]) -> io::Result<()> {
    let mut file = File::create(path)?;
    file.write_all(contents)?;
    file.sync_all()
}

/// Makes a rename in `directory` last.
fn sync_directory(directory: &Path) -> io::Result<()> {
    #[cfg(unix)]
    File::open(directory)?.sync_all()?;
    Ok(())
}

/// Copies a disk image, keeping its holes, so that the copy is whole or absent.
fn copy_disk(from: &Path, to: &Path) -> io::Result<()> {
    let part = to.with_extension("part");
    let copied = Command::new("cp")
        .args(["--sparse=always", "--"])
        .args([from, &part])
        .status()?;
    if !copied.success() {
        return Err(invalid(format!("cannot copy {}", from.display())));
    }
    File::open(&part)?.sync_all()?;
    fs::rename(part, to)
}

impl Device {
    pub fn create(devices: &Path, name: &str) -> io::Result<()> {
        if !plain(name) {
            return Err(invalid("a name is letters, digits, '-', '_' and '.'"));
        }
        fs::create_dir_all(devices)?;
        let directory = devices.join(name);
        fs::create_dir(&directory).map_err(|e| invalid(format!("{name}: {e}")))?;
        Self::open(devices, name)?.save()
    }

    /// Opens a device and keeps others out of it until dropped.
    pub fn open(devices: &Path, name: &str) -> io::Result<Self> {
        let directory = devices.join(name);
        if !plain(name) || !directory.is_dir() {
            return Err(invalid(format!("there is no device {name:?}")));
        }
        let lock = File::create(directory.join("lock"))?;
        lock.try_lock()
            .map_err(|_| invalid(format!("{name} is in use; is it running?")))?;
        let state = match fs::read_to_string(directory.join(STATE)) {
            Ok(text) => toml::from_str(&text).map_err(|e| invalid(format!("{STATE}: {e}")))?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => State::default(),
            Err(e) => return Err(e),
        };
        Ok(Self {
            directory,
            state,
            _lock: lock,
        })
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.directory.join(name)
    }

    pub fn save(&self) -> io::Result<()> {
        let text = toml::to_string(&self.state).map_err(|e| invalid(e.to_string()))?;
        let part = self.path("device.part");
        write_through(&part, text.as_bytes())?;
        fs::rename(part, self.path(STATE))?;
        sync_directory(&self.directory)
    }

    /// Puts a checked ROM in the slot that is not in use, and makes it pending.
    pub fn flash(&mut self, rom: &Rom) -> io::Result<Slot> {
        let about = &rom.about;
        if (about.profile.as_str(), about.architecture.as_str()) != PROFILE {
            return Err(invalid(format!(
                "this device is {}, and the ROM is for {} ({})",
                PROFILE.0, about.profile, about.architecture
            )));
        }
        let developer = rd_package::hex(&rom.developer);
        if self
            .state
            .developer
            .as_ref()
            .is_some_and(|d| *d != developer)
        {
            return Err(invalid("the ROM is signed by another developer"));
        }

        // Said to be empty first: an interrupted flash must not look like a system.
        let slot = self.state.target();
        self.state.clear_target();
        self.save()?;
        // The copy belonged to the system being written over.
        match fs::remove_file(self.path(COPY)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
        let part = self.path("slot.part");
        let place = self.path(slot.directory());
        for old in [&part, &place] {
            if old.is_dir() {
                fs::remove_dir_all(old)?;
            }
        }
        fs::create_dir(&part)?;
        write_through(&part.join("kernel"), rom.kernel)?;
        write_through(&part.join("initramfs"), rom.initramfs)?;
        if let Some(browser) = rom.browser {
            write_through(&part.join("browser.img"), browser)?;
        }
        write_through(&part.join("cmdline"), about.cmdline.as_bytes())?;
        sync_directory(&part)?;
        fs::rename(part, place)?;

        self.state.developer = Some(developer);
        self.state.flashed(about.version.clone());
        self.save()?;
        Ok(slot)
    }

    /// Readies the data disk for a boot of the pending system: keeps a copy before the first,
    /// and puts it back before another.
    pub fn prepare_data(&self) -> io::Result<()> {
        let (data, copy) = (self.path("data.img"), self.path(COPY));
        // A device's first system has nothing to protect.
        if self.state.active.is_none() || !data.is_file() {
            return Ok(());
        }
        if self.state.attempts == 0 {
            copy_disk(&data, &copy)
        } else {
            self.restore_data().map(|_| ())
        }
    }

    /// Puts the copy of the data disk back, if there is one. Says whether there was.
    pub fn restore_data(&self) -> io::Result<bool> {
        let copy = self.path(COPY);
        if !copy.is_file() {
            return Ok(false);
        }
        copy_disk(&copy, &self.path("data.img"))?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rd_package::SigningKey;
    use rd_rom::About;

    fn rom(version: &str, profile: &str, seed: u8) -> Vec<u8> {
        let about = About {
            version: version.into(),
            architecture: "x86_64".into(),
            profile: profile.into(),
            cmdline: "quiet".into(),
        };
        let key = SigningKey::from_bytes(&[seed; 32]);
        rd_rom::build(&about, version.as_bytes(), b"initramfs", None, &key).unwrap()
    }

    #[test]
    fn flashing_is_refused_or_complete() {
        let devices = std::env::temp_dir().join(format!("rd-vm-{}", std::process::id()));
        let _ = fs::remove_dir_all(&devices);
        Device::create(&devices, "phone").unwrap();
        assert!(Device::create(&devices, "phone").is_err());
        assert!(Device::create(&devices, "../out").is_err());

        let mut device = Device::open(&devices, "phone").unwrap();
        assert!(Device::open(&devices, "phone").is_err(), "in use");
        let flash =
            |device: &mut Device, file: Vec<u8>| device.flash(&rd_rom::verify(&file).unwrap());
        assert_eq!(flash(&mut device, rom("1", PROFILE.0, 1)).unwrap(), Slot::A);
        assert!(flash(&mut device, rom("2", "other", 1)).is_err());
        assert!(flash(&mut device, rom("2", PROFILE.0, 2)).is_err());
        assert_eq!(fs::read(device.path("a/kernel")).unwrap(), b"1");
        assert!(!device.path("a/browser.img").exists(), "none in the ROM");

        // What was saved is what was done.
        let saved = device.state.clone();
        drop(device);
        let device = Device::open(&devices, "phone").unwrap();
        assert_eq!(device.state, saved);
        drop(device);
        fs::remove_dir_all(devices).unwrap();
    }
}
