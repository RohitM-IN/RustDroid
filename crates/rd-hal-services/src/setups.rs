//! How each network is to be set up, as the user said, kept in a file.

use rd_interfaces::network::Setup;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{self, Write};
use std::path::PathBuf;

#[derive(Default, Serialize, Deserialize)]
struct Kept {
    #[serde(default)]
    wifi_off: bool,
    #[serde(default)]
    airplane: bool,
    /// Whether Wi-Fi was switched on again since airplane mode was.
    #[serde(default)]
    airplane_wifi: bool,
    #[serde(default)]
    wired_off: bool,
    #[serde(default)]
    wired: Setup,
    #[serde(default)]
    wifi: BTreeMap<String, Setup>,
}

pub struct Setups {
    file: PathBuf,
    kept: Kept,
}

impl Setups {
    /// Starts with nothing set if there is no file, or it cannot be read.
    pub fn open(file: PathBuf) -> Self {
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        let kept = toml::from_str(&text).unwrap_or_default();
        Self { file, kept }
    }

    /// Whether the Wi-Fi radio is to be on.
    pub fn wifi_enabled(&self) -> bool {
        if self.kept.airplane {
            self.kept.airplane_wifi
        } else {
            !self.kept.wifi_off
        }
    }

    /// In airplane mode too, and what is chosen there stays after it. Switching off what
    /// airplane mode had already switched off is not a choice, so does not.
    pub fn enable_wifi(&mut self, on: bool) -> io::Result<()> {
        if on != self.wifi_enabled() {
            self.kept.wifi_off = !on;
            self.kept.airplane_wifi = on && self.kept.airplane;
        }
        self.save()
    }

    pub fn airplane(&self) -> bool {
        self.kept.airplane
    }

    pub fn set_airplane(&mut self, on: bool) -> io::Result<()> {
        if on != self.kept.airplane {
            self.kept.airplane = on;
            self.kept.airplane_wifi = false;
        }
        self.save()
    }

    /// Whether the user wants the wired network.
    pub fn wired_enabled(&self) -> bool {
        !self.kept.wired_off
    }

    pub fn enable_wired(&mut self, on: bool) -> io::Result<()> {
        self.kept.wired_off = !on;
        self.save()
    }

    /// The Wi-Fi network of this name, or the wired one.
    pub fn get(&self, network: Option<&str>) -> Setup {
        match network {
            Some(name) => self.kept.wifi.get(name).cloned().unwrap_or_default(),
            None => self.kept.wired.clone(),
        }
    }

    /// Keeps a setup that passes its checks. The default one takes no room.
    pub fn set(&mut self, network: Option<&str>, setup: Setup) -> io::Result<()> {
        let manual = setup.manual.as_ref().map_or(Ok(()), |m| m.check());
        let proxy = setup.proxy.as_ref().map_or(Ok(()), |p| p.check());
        manual.and(proxy).map_err(io::Error::other)?;
        match network {
            Some(name) if setup == Setup::default() => {
                self.kept.wifi.remove(name);
            }
            Some(name) => {
                self.kept.wifi.insert(name.to_owned(), setup);
            }
            None => self.kept.wired = setup,
        }
        self.save()
    }

    /// Replaces the file in one step, so that it is never read half written, and has it on the
    /// disk before returning, so that losing power does not bring back what was switched off.
    fn save(&self) -> io::Result<()> {
        let text = toml::to_string(&self.kept).map_err(io::Error::other)?;
        let new = self.file.with_extension("new");
        let mut file = File::create(&new)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        std::fs::rename(new, &self.file)?;
        // The new name is the folder's to keep.
        match self.file.parent() {
            Some(folder) if cfg!(unix) => File::open(folder)?.sync_all(),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rd_interfaces::network::{Manual, Proxy};

    #[test]
    fn airplane_mode_switches_wifi_off_and_back() {
        let file = std::env::temp_dir().join(format!("rd-airplane-{}.toml", std::process::id()));
        let _ = std::fs::remove_file(&file);
        let mut setups = Setups::open(file.clone());
        setups.set_airplane(true).unwrap();
        assert!(!setups.wifi_enabled());
        assert!(Setups::open(file.clone()).airplane());
        setups.set_airplane(false).unwrap();
        assert!(setups.wifi_enabled());

        // Switched on again during it, and off again: off afterwards.
        setups.set_airplane(true).unwrap();
        setups.enable_wifi(true).unwrap();
        assert!(Setups::open(file.clone()).wifi_enabled());
        setups.enable_wifi(false).unwrap();
        setups.set_airplane(false).unwrap();
        assert!(!setups.wifi_enabled());

        // Off before it, and left alone: off afterwards. Switched on during it: on.
        setups.set_airplane(true).unwrap();
        setups.set_airplane(false).unwrap();
        assert!(!setups.wifi_enabled());
        setups.set_airplane(true).unwrap();
        setups.enable_wifi(true).unwrap();
        setups.set_airplane(false).unwrap();
        assert!(setups.wifi_enabled());
        std::fs::remove_file(file).unwrap();
    }

    #[test]
    fn what_is_set_is_there_after_a_restart() {
        let file = std::env::temp_dir().join(format!("rd-setups-{}.toml", std::process::id()));
        let _ = std::fs::remove_file(&file);
        let setup = Setup {
            manual: Some(Manual {
                address: [10, 0, 2, 20].into(),
                prefix: 24,
                gateway: None,
                dns: vec![[10, 0, 2, 3].into()],
            }),
            proxy: Some(Proxy {
                host: "proxy".into(),
                port: 8080,
                bypass: Vec::new(),
            }),
        };
        let mut setups = Setups::open(file.clone());
        setups.set(Some("A \"b\".c"), setup.clone()).unwrap();
        let mut again = Setups::open(file.clone());
        assert_eq!(again.get(Some("A \"b\".c")), setup);
        assert_eq!(again.get(None), Setup::default());
        again.enable_wifi(false).unwrap();
        assert!(!Setups::open(file.clone()).wifi_enabled());
        again.set(Some("A \"b\".c"), Setup::default()).unwrap();
        assert!(Setups::open(file.clone()).kept.wifi.is_empty());
        std::fs::remove_file(file).unwrap();
    }
}
