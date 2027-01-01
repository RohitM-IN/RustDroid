//! How each network is to be set up, as the user said, kept in a file.

use rd_interfaces::network::Setup;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io;
use std::path::PathBuf;

#[derive(Default, Serialize, Deserialize)]
struct Kept {
    #[serde(default)]
    wifi_off: bool,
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

    pub fn wifi_enabled(&self) -> bool {
        !self.kept.wifi_off
    }

    pub fn enable_wifi(&mut self, on: bool) -> io::Result<()> {
        self.kept.wifi_off = !on;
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

    /// Replaces the file in one step, so that it is never read half written.
    fn save(&self) -> io::Result<()> {
        let text = toml::to_string(&self.kept).map_err(io::Error::other)?;
        let new = self.file.with_extension("new");
        std::fs::write(&new, text)?;
        std::fs::rename(new, &self.file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rd_interfaces::network::{Manual, Proxy};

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
