//! What a connected network is using, and the wired network's page.

use crate::wifi;
use rd_interfaces::network::{Manual, Modes};
use rd_settings_kit::{Control, Error, Outcome, Panel, Row, Section, group};
use std::net::Ipv4Addr;

/// The hardware address of an interface, if there is such a one.
pub fn mac(interface: &str) -> Result<Option<String>, Error> {
    let found = crate::interfaces()?;
    Ok(found
        .into_iter()
        .find(|i| i.name == interface)
        .map(|i| i.mac))
}

fn mask(prefix: u8) -> Ipv4Addr {
    let host = u32::MAX.checked_shr(u32::from(prefix)).unwrap_or(0);
    Ipv4Addr::from(!host)
}

/// A row for each thing known.
pub fn rows(using: Option<&Manual>, mac: Option<&str>) -> Vec<Row> {
    let mut rows = Vec::new();
    if let Some(link) = using {
        rows.push(Row::new("IP address", link.address.to_string()));
        if let Some(gateway) = link.gateway {
            rows.push(Row::new("Gateway", gateway.to_string()));
        }
        rows.push(Row::new("Subnet mask", mask(link.prefix).to_string()));
        if !link.dns.is_empty() {
            let dns: Vec<String> = link.dns.iter().map(Ipv4Addr::to_string).collect();
            rows.push(Row::new("DNS", dns.join(", ")));
        }
    }
    if let Some(mac) = mac {
        rows.push(Row::new("MAC address", mac));
    }
    rows
}

#[derive(Default)]
pub struct Wired {
    using: Option<Manual>,
    mac: Option<String>,
    modes: Option<Modes>,
}

impl Panel for Wired {
    fn title(&self) -> String {
        "Ethernet".into()
    }

    fn live(&self) -> bool {
        true
    }

    fn load(&mut self) -> Result<(), Error> {
        self.using = wifi::using(None)?;
        self.mac = mac("eth0")?;
        self.modes = wifi::modes()?;
        Ok(())
    }

    fn sections(&self) -> Vec<Section> {
        let state = if self.using.is_some() {
            "Connected"
        } else {
            "Not connected"
        };
        let mut top = vec![Row::new(state, "")];
        match self.modes {
            Some(modes) if modes.airplane => {
                top.push(Row::new("Off in airplane mode", ""));
            }
            Some(Modes {
                wired: Some(on), ..
            }) => {
                let switch = Row::new("Use this network", "As mobile data in quick settings")
                    .control(Control::Switch(on))
                    .does(if on { "off" } else { "on" });
                top.push(switch);
            }
            _ => {}
        }
        top.push(Row::new("IP and proxy", "Edit").opens("network/ip"));
        let mut sections = group(top);
        let about = rows(self.using.as_ref(), self.mac.as_deref());
        sections.push(Section::new("Network details", about));
        sections
    }

    fn act(&mut self, command: &str) -> Result<Outcome, Error> {
        wifi::enable_wired(command == "on")?;
        Ok(Outcome::Stay)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_prefix_is_shown_as_a_mask() {
        assert_eq!(mask(24), Ipv4Addr::new(255, 255, 255, 0));
        assert_eq!(mask(30), Ipv4Addr::new(255, 255, 255, 252));
        assert_eq!(mask(0), Ipv4Addr::UNSPECIFIED);
    }
}
