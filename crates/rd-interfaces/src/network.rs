//! The `network` interface.

use super::*;
use std::net::Ipv4Addr;

pub const NAME: &str = "rustdroid.network";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Interface {
    pub name: String,
    pub mac: String,
    pub mtu: u32,
    pub up: bool,
    /// Its IPv4 address, if it has been given one.
    pub address: Option<String>,
}

/// How a Wi-Fi network is protected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Security {
    Open,
    Wpa2,
    /// Takes either.
    Wpa2Wpa3,
    Wpa3,
}

/// How many of the three arcs of the Wi-Fi symbol a signal of so many dBm reaches.
pub fn reach(signal: i32) -> u8 {
    match signal {
        -55.. => 3,
        -70.. => 2,
        _ => 1,
    }
}

/// A Wi-Fi network in range.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Access {
    pub ssid: String,
    /// In dBm: nearer to zero is stronger.
    pub signal: i32,
    pub security: Security,
    /// Whether it has been joined before, and so needs no password now.
    pub saved: bool,
    /// Whether joining it failed lately, as it does with a wrong password.
    pub refused: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wifi {
    /// Whether the user has it switched on.
    pub enabled: bool,
    /// The network joined, by name.
    pub connected: Option<String>,
    /// Strongest first.
    pub networks: Vec<Access>,
}

/// An address and name servers set by hand, in place of what the network gives out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manual {
    pub address: Ipv4Addr,
    /// Bits of the address that name the network.
    pub prefix: u8,
    pub gateway: Option<Ipv4Addr>,
    pub dns: Vec<Ipv4Addr>,
}

/// An address that one machine can have, or be reached at.
fn usable(address: Ipv4Addr) -> bool {
    !(address.is_unspecified()
        || address.is_loopback()
        || address.is_multicast()
        || address.is_broadcast())
}

impl Manual {
    /// Why it cannot be used, if it cannot.
    pub fn check(&self) -> Result<(), &'static str> {
        if !(1..=30).contains(&self.prefix) {
            return Err("The prefix length is 1 to 30");
        }
        if !usable(self.address) {
            return Err("That address cannot be used");
        }
        let network = |a: Ipv4Addr| u32::from(a) >> (32 - u32::from(self.prefix));
        let outside = |g| !usable(g) || network(g) != network(self.address);
        if self.gateway.is_some_and(outside) {
            return Err("The gateway is not on the same network");
        }
        // A name server may be on this machine, so only what is nobody's is refused.
        if self.dns.len() > 3 || self.dns.iter().any(Ipv4Addr::is_unspecified) {
            return Err("A name server address cannot be used");
        }
        Ok(())
    }
}

/// A server that web requests are to go through. Programs that make them are to honour it;
/// nothing forces them to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Proxy {
    pub host: String,
    pub port: u16,
    /// Hosts, or domains with everything under them, to be reached directly.
    pub bypass: Vec<String>,
}

fn name(text: &str) -> bool {
    let fits = |b: u8| b.is_ascii_alphanumeric() || b"-._".contains(&b);
    !text.is_empty() && text.len() <= 253 && text.bytes().all(fits)
}

impl Proxy {
    pub fn check(&self) -> Result<(), &'static str> {
        if !name(&self.host) {
            return Err("The proxy is a name or an address");
        }
        if self.port == 0 {
            return Err("The port is 1 to 65535");
        }
        let fits = |b: &String| name(b.strip_prefix("*.").unwrap_or(b));
        if self.bypass.len() > 32 || !self.bypass.iter().all(fits) {
            return Err("Bypass is a list of names, with commas");
        }
        Ok(())
    }

    /// Whether requests to `host` go through it.
    pub fn used_for(&self, host: &str) -> bool {
        let under = |domain: &str| {
            let domain = domain.trim_start_matches("*.").trim_start_matches('.');
            let above = host.len().checked_sub(domain.len() + 1);
            host.eq_ignore_ascii_case(domain)
                || above.is_some_and(|at| {
                    host.as_bytes()[at] == b'.'
                        && host.as_bytes()[at + 1..].eq_ignore_ascii_case(domain.as_bytes())
                })
        };
        !(under("localhost") || host.starts_with("127.") || self.bypass.iter().any(|b| under(b)))
    }
}

/// How one network is set up.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Setup {
    /// `None` for what DHCP says.
    pub manual: Option<Manual>,
    pub proxy: Option<Proxy>,
}

/// What is switched for the device as a whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Modes {
    /// Airplane mode: switching it on switches the radios and mobile data off.
    pub airplane: bool,
    /// Whether the user wants the wired network, which stands in for mobile data until there is
    /// a modem. It is not used in airplane mode. `None` if the device has none.
    pub wired: Option<bool>,
}

impl Modes {
    /// Whether the wired network is in use, as far as these switches go.
    pub fn wired_on(&self) -> bool {
        self.wired == Some(true) && !self.airplane
    }
}

// Everything but `Interfaces` and `ActiveProxy` is for the system alone: which networks are in range says where
// the device is.
methods!("rustdroid.network" version 7 {
    Interfaces = 0 (()) -> Vec<Interface>;
    // Nothing, if the device has no Wi-Fi.
    Status = 1 (()) -> Option<Wifi>;
    Scan = 2 (()) -> ();
    // The name of the network, and its password unless it is open or saved.
    Join = 3 ((String, Option<String>)) -> ();
    Forget = 4 (String) -> ();
    // The names of the Wi-Fi networks joined before, in range or not.
    Saved = 5 (()) -> Vec<String>;
    // A Wi-Fi network by name, or the wired one.
    ReadSetup = 6 (Option<String>) -> Setup;
    Configure = 7 ((Option<String>, Setup)) -> ();
    // The proxy of the network in use, for applications that may use the network.
    ActiveProxy = 8 (()) -> Option<Proxy>;
    // What the network is using now, however it came by it, if it is the one connected.
    Using = 9 (Option<String>) -> Option<Manual>;
    // Switches Wi-Fi on or off.
    Enable = 10 (bool) -> ();
    // Leaves the Wi-Fi network joined, until one is chosen again.
    Disconnect = 11 (()) -> ();
    // Joins a network by a name typed, which need not be one that says its name. The password
    // is for all but an open one.
    Add = 12 ((String, Security, Option<String>)) -> ();
    ReadModes = 13 (()) -> Modes;
    // Wi-Fi can be switched on again while it is on; leaving it restores what there was.
    SetAirplane = 14 (bool) -> ();
    EnableWired = 15 (bool) -> ();
});

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_manual_address_is_checked() {
        let good = Manual {
            address: Ipv4Addr::new(192, 168, 1, 20),
            prefix: 24,
            gateway: Some(Ipv4Addr::new(192, 168, 1, 1)),
            dns: vec![Ipv4Addr::new(1, 1, 1, 1)],
        };
        assert!(good.check().is_ok());
        let far = Some(Ipv4Addr::new(192, 168, 2, 1));
        let wrong = [
            Manual {
                prefix: 0,
                ..good.clone()
            },
            Manual {
                prefix: 33,
                ..good.clone()
            },
            Manual {
                address: Ipv4Addr::BROADCAST,
                ..good.clone()
            },
            Manual {
                gateway: far,
                ..good.clone()
            },
        ];
        assert!(wrong.iter().all(|m| m.check().is_err()));
    }

    #[test]
    fn a_proxy_is_bypassed_for_what_is_listed() {
        let proxy = Proxy {
            host: "proxy.lan".into(),
            port: 3128,
            bypass: vec!["*.home".into(), "example.org".into()],
        };
        assert!(proxy.check().is_ok());
        assert!(proxy.used_for("example.com"));
        assert!(proxy.used_for("notexample.org"));
        for direct in ["localhost", "127.0.0.1", "nas.home", "a.Example.ORG"] {
            assert!(!proxy.used_for(direct), "{direct}");
        }
        let spaced = Proxy {
            host: "a b".into(),
            ..proxy
        };
        assert!(spaced.check().is_err());
    }
}
