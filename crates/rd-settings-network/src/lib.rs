//! Network & internet.

use rd_interfaces::network::{Interface, Wifi};
use rd_settings_kit::{Entry, Error, Icon, Outcome, Panel, Row, Section, group};

mod saved;
mod setup;
mod wifi;

pub const ENTRY: Entry = Entry {
    title: "Network & internet",
    icon: Icon::Network,
    route: "network",
    keywords: "wifi ethernet connection",
};

#[cfg(target_os = "linux")]
fn interfaces() -> Result<Vec<Interface>, Error> {
    use rd_interfaces::network::{Interfaces, NAME};
    let mut found = rd_service::connect(NAME)?.invoke::<Interfaces>(&())?;
    // The machine talking to itself is of no interest.
    found.retain(|i| i.name != "lo");
    Ok(found)
}

#[cfg(not(target_os = "linux"))]
fn interfaces() -> Result<Vec<Interface>, Error> {
    Ok(Vec::new())
}

pub fn summary() -> String {
    if let Some(name) = wifi::status().ok().flatten().and_then(|w| w.connected) {
        return name;
    }
    match interfaces() {
        Ok(found) if found.iter().any(|i| i.up && i.address.is_some()) => "Connected".into(),
        Ok(_) => "Offline".into(),
        Err(_) => "Unknown".into(),
    }
}

/// `""` for the section's page, `wifi/NAME` for one Wi-Fi network's, `saved` for those kept,
/// and `ip` or `ip/NAME` for how the wired or a Wi-Fi network is set up.
pub fn open(rest: &str) -> Option<Box<dyn Panel>> {
    if rest.is_empty() {
        return Some(Box::<Network>::default());
    }
    if rest == "saved" {
        return Some(Box::<saved::Page>::default());
    }
    if rest == "ip" {
        return Some(Box::new(setup::Page::new(None)));
    }
    if let Some(ssid) = rest.strip_prefix("ip/") {
        return Some(Box::new(setup::Page::new(Some(ssid))));
    }
    let ssid = rest.strip_prefix("wifi/")?;
    Some(Box::new(wifi::Page::new(ssid)))
}

#[derive(Default)]
struct Network {
    interfaces: Vec<Interface>,
    wifi: Option<Wifi>,
}

impl Panel for Network {
    fn title(&self) -> String {
        ENTRY.title.into()
    }

    /// Joining and getting an address both finish after they were asked for.
    fn live(&self) -> bool {
        true
    }

    fn load(&mut self) -> Result<(), Error> {
        self.interfaces = interfaces()?;
        // The page still has the interfaces to show when Wi-Fi does not answer.
        self.wifi = wifi::status().unwrap_or_else(|e| {
            println!("[SETTINGS] Wi-Fi: {e}");
            None
        });
        Ok(())
    }

    fn sections(&self) -> Vec<Section> {
        let mut sections = self.wifi.as_ref().map(wifi::sections).unwrap_or_default();
        if self.interfaces.is_empty() {
            sections.extend(group(vec![Row::new("No interfaces", "")]));
            return sections;
        }
        let rows = self
            .interfaces
            .iter()
            .map(|i| {
                let state = match (&i.address, i.up) {
                    (Some(address), true) => address.as_str(),
                    (None, true) => "No address",
                    _ => "Off",
                };
                Row::new(&i.name, format!("{state} · {}", i.mac))
                    .found_by("ethernet mac ip address")
            })
            .collect();
        sections.push(Section::new("Interfaces", rows));
        // With simulated Wi-Fi there is no wired interface.
        if self.interfaces.iter().any(|i| i.name == "eth0") {
            let row = Row::new("Wired network", "IP address and proxy")
                .found_by("ethernet static dns gateway proxy")
                .opens("network/ip");
            sections.extend(group(vec![row]));
        }
        sections
    }

    fn act(&mut self, _command: &str) -> Result<Outcome, Error> {
        wifi::scan()?;
        Ok(Outcome::Stay)
    }
}
