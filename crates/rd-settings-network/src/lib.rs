//! Network & internet.

use rd_interfaces::network::Interface;
use rd_settings_kit::{Entry, Error, Icon, Panel, Row, Section, group};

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
    match interfaces() {
        Ok(found) if found.iter().any(|i| i.up && i.address.is_some()) => "Connected".into(),
        Ok(_) => "Offline".into(),
        Err(_) => "Unknown".into(),
    }
}

pub fn open(rest: &str) -> Option<Box<dyn Panel>> {
    rest.is_empty()
        .then(|| Box::<Network>::default() as Box<dyn Panel>)
}

#[derive(Default)]
struct Network {
    interfaces: Vec<Interface>,
}

impl Panel for Network {
    fn title(&self) -> String {
        ENTRY.title.into()
    }

    fn load(&mut self) -> Result<(), Error> {
        self.interfaces = interfaces()?;
        Ok(())
    }

    fn sections(&self) -> Vec<Section> {
        if self.interfaces.is_empty() {
            return group(vec![Row::new("No interfaces", "")]);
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
        vec![Section::new("Interfaces", rows)]
    }
}
