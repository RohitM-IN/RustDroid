//! The Wi-Fi networks in range, and the page of each.

use crate::details;
use rd_interfaces::network::{Access, Manual, Modes, Security, Wifi, reach};
use rd_settings_kit::{Error, Icon, Outcome, Panel, Row, Section, group};

#[cfg(target_os = "linux")]
mod service {
    use super::*;
    use rd_interfaces::network::{
        Add, Disconnect, Enable, EnableWired, Forget, Join, NAME, ReadModes, Saved, Scan,
        SetAirplane, Status, Using,
    };
    use rd_service::connect;

    pub fn status() -> Result<Option<Wifi>, Error> {
        Ok(connect(NAME)?.invoke::<Status>(&())?)
    }

    pub fn add(ssid: &str, security: Security, password: Option<&str>) -> Result<(), Error> {
        let args = (ssid.to_owned(), security, password.map(str::to_owned));
        Ok(connect(NAME)?.invoke::<Add>(&args)?)
    }

    pub fn using(network: Option<&str>) -> Result<Option<Manual>, Error> {
        Ok(connect(NAME)?.invoke::<Using>(&network.map(str::to_owned))?)
    }

    pub fn enable(on: bool) -> Result<(), Error> {
        Ok(connect(NAME)?.invoke::<Enable>(&on)?)
    }

    pub fn disconnect() -> Result<(), Error> {
        Ok(connect(NAME)?.invoke::<Disconnect>(&())?)
    }

    pub fn modes() -> Result<Option<Modes>, Error> {
        Ok(Some(connect(NAME)?.invoke::<ReadModes>(&())?))
    }

    pub fn set_airplane(on: bool) -> Result<(), Error> {
        Ok(connect(NAME)?.invoke::<SetAirplane>(&on)?)
    }

    pub fn enable_wired(on: bool) -> Result<(), Error> {
        Ok(connect(NAME)?.invoke::<EnableWired>(&on)?)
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

    pub fn add(_ssid: &str, _security: Security, _password: Option<&str>) -> Result<(), Error> {
        Ok(())
    }

    pub fn using(_network: Option<&str>) -> Result<Option<Manual>, Error> {
        Ok(None)
    }

    pub fn enable(_on: bool) -> Result<(), Error> {
        Ok(())
    }

    pub fn disconnect() -> Result<(), Error> {
        Ok(())
    }

    pub fn modes() -> Result<Option<Modes>, Error> {
        Ok(None)
    }

    pub fn set_airplane(_on: bool) -> Result<(), Error> {
        Ok(())
    }

    pub fn enable_wired(_on: bool) -> Result<(), Error> {
        Ok(())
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

pub use service::{add, enable, enable_wired, modes, saved, scan, set_airplane, status, using};

/// Joins a network that needs no password typed.
pub fn join(ssid: &str) -> Result<(), Error> {
    service::join(ssid, None)
}

/// What a kind of protection is called.
pub fn named(security: Security) -> &'static str {
    match security {
        Security::Open => "None",
        Security::Wpa2 => "WPA2",
        Security::Wpa2Wpa3 => "WPA2/WPA3",
        Security::Wpa3 => "WPA3",
    }
}

/// How a signal of so many dBm is described.
fn strength(signal: i32) -> &'static str {
    match reach(signal) {
        3 => "Strong",
        2 => "Fair",
        _ => "Weak",
    }
}

/// As on Android: the network joined comes first, and choosing another joins it, unless it
/// needs a password typed, which its own page asks for.
pub fn sections(wifi: &Wifi) -> Vec<Section> {
    if !wifi.enabled {
        let off = Row::new("Wi-Fi is off", "Switch it on to see networks");
        return group(vec![off]);
    }
    let row = |n: &Access| {
        let joined = wifi.connected.as_ref() == Some(&n.ssid);
        let state = if joined {
            "Connected"
        } else if n.refused {
            "Check password"
        } else if n.saved {
            "Saved"
        } else if n.security != Security::Open {
            "Secured"
        } else {
            "Open"
        };
        let locked = n.security != Security::Open;
        let row = Row::new(&n.ssid, format!("{state} · {}", strength(n.signal)))
            .icon(Icon::Wifi(reach(n.signal), locked))
            .found_by("wifi wireless");
        if joined || n.refused || (n.security != Security::Open && !n.saved) {
            row.opens(format!("network/wifi/{}", n.ssid))
        } else {
            row.does(format!("join/{}", n.ssid))
        }
    };
    let (joined, others): (Vec<&Access>, Vec<&Access>) = wifi
        .networks
        .iter()
        .partition(|n| wifi.connected.as_ref() == Some(&n.ssid));
    let mut sections = Vec::new();
    if !joined.is_empty() {
        sections.extend(group(joined.into_iter().map(row).collect()));
    }
    let mut rows: Vec<Row> = others.into_iter().map(row).collect();
    rows.push(
        Row::new("Add network", "Hidden, or not listed")
            .found_by("wifi hidden wpa3")
            .opens("network/add"),
    );
    rows.push(Row::new("Refresh", "Look for networks again").does("scan"));
    rows.push(
        Row::new("Saved networks", "")
            .found_by("wifi forget")
            .opens("network/saved"),
    );
    sections.push(Section::new("Available networks", rows));
    sections
}

/// One network.
pub struct Page {
    ssid: String,
    wifi: Option<Wifi>,
    /// Whether it is kept, in range or not.
    saved: bool,
    /// What it is using, while connected.
    using: Option<Manual>,
    /// The hardware address of the radio.
    mac: Option<String>,
    /// Why the last password was not tried.
    refused: bool,
}

impl Page {
    pub fn new(ssid: &str) -> Self {
        Self {
            ssid: ssid.into(),
            wifi: None,
            saved: false,
            using: None,
            mac: None,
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

    /// Whether a password is to be typed: none is kept, or the one kept did not work.
    fn asks(&self) -> bool {
        self.found().is_some_and(|n| {
            n.security != Security::Open && !self.connected() && (!self.saved || n.refused)
        })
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
        self.using = using(Some(&self.ssid))?;
        self.mac = details::mac("wlan0")?;
        Ok(())
    }

    fn sections(&self) -> Vec<Section> {
        let (saved, found) = (self.saved, self.found());
        let secured = found.is_some_and(|n| n.security != Security::Open);
        let mut rows = Vec::new();
        if self.connected() {
            rows.push(Row::new("Connected", ""));
            rows.push(Row::new("Disconnect", "").does("leave"));
        } else if found.is_none() {
            // A hidden network is not seen until it is asked for.
            rows.push(Row::new("Not in range", ""));
            if saved {
                rows.push(Row::new("Connect", "").does("join"));
            }
        } else if found.is_some_and(|n| n.refused) {
            rows.push(Row::new("Could not connect", "Check the password"));
        } else if saved || !secured {
            rows.push(Row::new("Connect", "").does("join"));
        }
        if saved {
            let detail = "The password will be asked for again";
            rows.push(Row::new("Forget", detail).does("forget"));
            let setup = format!("network/ip/{}", self.ssid);
            rows.push(Row::new("IP and proxy", "Edit").opens(setup));
        }
        if self.asks() {
            let detail = if self.refused {
                "A password is 8 to 63 characters"
            } else {
                "Type it, then press Enter"
            };
            rows.push(Row::new("Password", detail));
        }
        let mut sections = group(rows);
        let mut about = Vec::new();
        if let Some(network) = found {
            about.push(Row::new("Signal strength", strength(network.signal)));
            about.push(Row::new("Security", named(network.security)));
        }
        about.extend(details::rows(self.using.as_ref(), self.mac.as_deref()));
        if saved || self.connected() {
            sections.push(Section::new("Network details", about));
        }
        sections
    }

    fn prompt(&self) -> Option<&'static str> {
        self.asks().then_some("Password")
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
        match command {
            "forget" => service::forget(&self.ssid)?,
            "leave" => service::disconnect()?,
            _ => service::join(&self.ssid, None)?,
        }
        Ok(Outcome::Leave)
    }

    /// Choosing a network is not a setting to search for.
    fn searchable(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_password_that_did_not_work_is_asked_for_again() {
        let mut page = Page::new("Home");
        let mut network = Access {
            ssid: "Home".into(),
            signal: -50,
            security: Security::Wpa2,
            saved: true,
            refused: false,
        };
        let show = |page: &mut Page, network: &Access| {
            page.wifi = Some(Wifi {
                enabled: true,
                connected: None,
                networks: vec![network.clone()],
            });
        };
        page.saved = true;
        show(&mut page, &network);
        assert_eq!(page.prompt(), None);
        network.refused = true;
        show(&mut page, &network);
        assert_eq!(page.prompt(), Some("Password"));
        network.security = Security::Open;
        show(&mut page, &network);
        assert_eq!(page.prompt(), None);
    }
}
