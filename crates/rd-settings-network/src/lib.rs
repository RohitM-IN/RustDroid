//! Network & internet.

use rd_interfaces::network::{Interface, Modes, Wifi};
use rd_settings_kit::{Control, Entry, Error, Icon, Outcome, Panel, Row, Section, group};

mod add;
mod details;
mod saved;
mod setup;
mod wifi;

pub const ENTRY: Entry = Entry {
    title: "Network & internet",
    icon: Icon::Network,
    route: "network",
    keywords: "wifi ethernet connection airplane",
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

/// `""` for the section's page, `wifi/NAME` for one Wi-Fi network's, `add` for joining one by name, `saved` for those kept,
/// `wired` for the wired network's, and `ip` or `ip/NAME` for setting one up by hand.
pub fn open(rest: &str) -> Option<Box<dyn Panel>> {
    if rest.is_empty() {
        return Some(Box::<Network>::default());
    }
    if rest == "add" {
        return Some(Box::<add::Page>::default());
    }
    if rest == "saved" {
        return Some(Box::<saved::Page>::default());
    }
    if rest == "wired" {
        return Some(Box::<details::Wired>::default());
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

/// The wired network's row, if there is a wired interface. With simulated Wi-Fi there is none.
fn ethernet(interfaces: &[Interface], modes: Option<Modes>) -> Option<Row> {
    let wired = interfaces.iter().find(|i| i.name == "eth0")?;
    let switched_off = modes.is_some_and(|m| !m.wired_on());
    let state = match (&wired.address, wired.up) {
        _ if switched_off => "Off",
        (Some(_), true) => "Connected",
        (None, true) => "No address",
        _ => "Off",
    };
    Some(
        Row::new("Ethernet", state)
            .found_by("wired static dns gateway proxy ip address")
            .opens("network/wired"),
    )
}

#[derive(Default)]
struct Network {
    interfaces: Vec<Interface>,
    wifi: Option<Wifi>,
    modes: Option<Modes>,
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
        self.modes = wifi::modes()?;
        // The page still has the wired network to show when Wi-Fi does not answer.
        self.wifi = wifi::status().unwrap_or_else(|e| {
            println!("[SETTINGS] Wi-Fi: {e}");
            None
        });
        Ok(())
    }

    fn sections(&self) -> Vec<Section> {
        let mut sections = Vec::new();
        if let Some(wifi) = &self.wifi {
            let switch = Row::new("Wi-Fi", "")
                .control(Control::Switch(wifi.enabled))
                .found_by("wireless")
                .does(if wifi.enabled { "off" } else { "on" });
            sections.extend(group(vec![switch]));
            sections.extend(wifi::sections(wifi));
        }
        if let Some(row) = ethernet(&self.interfaces, self.modes) {
            sections.extend(group(vec![row]));
        }
        if sections.is_empty() {
            sections = group(vec![Row::new("No network hardware", "")]);
        }
        if let Some(modes) = self.modes {
            let switch = Row::new("Airplane mode", "")
                .control(Control::Switch(modes.airplane))
                .found_by("flight")
                .does(if modes.airplane { "land" } else { "airplane" });
            sections.extend(group(vec![switch]));
        }
        sections
    }

    fn act(&mut self, command: &str) -> Result<Outcome, Error> {
        match command {
            "on" | "off" => wifi::enable(command == "on")?,
            "scan" => wifi::scan()?,
            "airplane" | "land" => wifi::set_airplane(command == "airplane")?,
            _ => {
                if let Some(ssid) = command.strip_prefix("join/") {
                    wifi::join(ssid)?;
                }
            }
        }
        Ok(Outcome::Stay)
    }
}
