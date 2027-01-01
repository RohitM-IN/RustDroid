//! The Wi-Fi networks in range, and the page of each.

use rd_interfaces::network::{Access, Wifi};
use rd_settings_kit::{Error, Outcome, Panel, Row, Section, group};

#[cfg(target_os = "linux")]
mod service {
    use super::*;
    use rd_interfaces::network::{Forget, Join, NAME, Saved, Scan, Status};
    use rd_service::connect;

    pub fn status() -> Result<Option<Wifi>, Error> {
        Ok(connect(NAME)?.invoke::<Status>(&())?)
    }

    pub fn saved() -> Result<Vec<String>, Error> {
        Ok(connect(NAME)?.invoke::<Saved>(&())?)
    }

    pub fn scan() -> Result<(), Error> {
        Ok(connect(NAME)?.invoke::<Scan>(&())?)
    }

    pub fn join(ssid: &str, password: Option<&str>) -> Result<(), Error> {
        let args = (ssid.to_owned(), password.map(str::to_owned));
        Ok(connect(NAME)?.invoke::<Join>(&args)?)
    }

    pub fn forget(ssid: &str) -> Result<(), Error> {
        Ok(connect(NAME)?.invoke::<Forget>(&ssid.to_owned())?)
    }
}

#[cfg(not(target_os = "linux"))]
mod service {
    use super::*;

    pub fn status() -> Result<Option<Wifi>, Error> {
        Ok(None)
    }

    pub fn saved() -> Result<Vec<String>, Error> {
        Ok(Vec::new())
    }

    pub fn scan() -> Result<(), Error> {
        Ok(())
    }

    pub fn join(_ssid: &str, _password: Option<&str>) -> Result<(), Error> {
        Ok(())
    }

    pub fn forget(_ssid: &str) -> Result<(), Error> {
        Ok(())
    }
}

pub use service::{saved, scan, status};

/// How a signal of so many dBm is described.
fn strength(signal: i32) -> &'static str {
    match signal {
        -55.. => "Strong",
        -70.. => "Fair",
        _ => "Weak",
    }
}

pub fn sections(wifi: &Wifi) -> Vec<Section> {
    let mut rows: Vec<Row> = wifi
        .networks
        .iter()
        .map(|n| {
            let state = if wifi.connected.as_ref() == Some(&n.ssid) {
                "Connected"
            } else if n.refused {
                "Check password"
            } else if n.saved {
                "Saved"
            } else if n.secured {
                "Secured"
            } else {
                "Open"
            };
            Row::new(&n.ssid, format!("{state} · {}", strength(n.signal)))
                .found_by("wifi wireless")
                .opens(format!("network/wifi/{}", n.ssid))
        })
        .collect();
    rows.push(Row::new("Refresh", "Look for networks again").does("scan"));
    rows.push(
        Row::new("Saved networks", "")
            .found_by("wifi forget")
            .opens("network/saved"),
    );
    vec![Section::new("Wi-Fi", rows)]
}

/// One network.
pub struct Page {
    ssid: String,
    wifi: Option<Wifi>,
    /// Whether it is kept, in range or not.
    saved: bool,
    /// Why the last password was not tried.
    refused: bool,
}

impl Page {
    pub fn new(ssid: &str) -> Self {
        Self {
            ssid: ssid.into(),
            wifi: None,
            saved: false,
            refused: false,
        }
    }

    fn connected(&self) -> bool {
        let joined = self.wifi.as_ref().and_then(|w| w.connected.as_ref());
        joined == Some(&self.ssid)
    }

    /// What the last look found of it, if it is in range.
    fn found(&self) -> Option<&Access> {
        let mut found = self.wifi.iter().flat_map(|w| &w.networks);
        found.find(|n| n.ssid == self.ssid)
    }
}

impl Panel for Page {
    fn title(&self) -> String {
        self.ssid.clone()
    }

    fn live(&self) -> bool {
        true
    }

    fn load(&mut self) -> Result<(), Error> {
        self.wifi = service::status()?;
        self.saved = service::saved()?.contains(&self.ssid);
        Ok(())
    }

    fn sections(&self) -> Vec<Section> {
        let (saved, found) = (self.saved, self.found());
        let secured = found.is_some_and(|n| n.secured);
        let mut rows = Vec::new();
        if self.connected() {
            rows.push(Row::new("Connected", ""));
        } else if found.is_none() {
            rows.push(Row::new("Not in range", ""));
        } else if saved || !secured {
            rows.push(Row::new("Connect", "").does("join"));
        }
        if saved {
            let setup = format!("network/ip/{}", self.ssid);
            rows.push(Row::new("IP address and proxy", "").opens(setup));
            let detail = "The password will be asked for again";
            rows.push(Row::new("Forget", detail).does("forget"));
        } else if secured {
            let detail = if self.refused {
                "A password is 8 to 63 characters"
            } else {
                "Type it, then press Enter"
            };
            rows.push(Row::new("Password", detail));
        }
        group(rows)
    }

    fn prompt(&self) -> Option<&'static str> {
        let secured = self.found().is_some_and(|n| n.secured);
        (secured && !self.saved && !self.connected()).then_some("Password")
    }

    fn enter(&mut self, text: &str) -> Result<Outcome, Error> {
        self.refused = !(8..=63).contains(&text.len());
        if self.refused {
            return Ok(Outcome::Stay);
        }
        service::join(&self.ssid, Some(text))?;
        Ok(Outcome::Leave)
    }

    fn act(&mut self, command: &str) -> Result<Outcome, Error> {
        if command == "forget" {
            service::forget(&self.ssid)?;
        } else {
            service::join(&self.ssid, None)?;
        }
        Ok(Outcome::Leave)
    }

    /// Choosing a network is not a setting to search for.
    fn searchable(&self) -> bool {
        false
    }
}
