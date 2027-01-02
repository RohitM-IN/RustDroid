//! Wi-Fi, through the control socket of `wpa_supplicant`: short text commands and replies.

use rd_interfaces::network::{Access, Security, Wifi};

/// From the flags of a scan result, such as `[WPA2-PSK+SAE-CCMP][ESS]`.
fn security(flags: &str) -> Security {
    match (flags.contains("SAE"), flags.contains("PSK")) {
        (true, true) => Security::Wpa2Wpa3,
        (true, false) => Security::Wpa3,
        _ if flags.contains("WPA") || flags.contains("WEP") => Security::Wpa2,
        _ => Security::Open,
    }
}

/// The settings a network of this security needs, besides its name.
fn settings(security: Security, password: &str) -> Vec<(&'static str, String)> {
    let psk = ("psk", format!("\"{password}\""));
    // WPA3 insists on protected management frames, and a network taking both allows them.
    let (keys, frames) = match security {
        Security::Open => return vec![("key_mgmt", "NONE".into())],
        Security::Wpa2 => return vec![psk],
        Security::Wpa2Wpa3 => ("WPA-PSK SAE", "1"),
        Security::Wpa3 => ("SAE", "2"),
    };
    vec![
        ("key_mgmt", keys.into()),
        ("ieee80211w", frames.into()),
        psk,
    ]
}

/// Undoes the escapes `wpa_supplicant` writes network names with.
fn unescape(text: &str) -> String {
    let mut bytes = Vec::new();
    let mut rest = text.bytes();
    while let Some(byte) = rest.next() {
        if byte != b'\\' {
            bytes.push(byte);
            continue;
        }
        match rest.next() {
            Some(b'x') => {
                let digits = [rest.next(), rest.next()];
                let value = match digits {
                    [Some(a), Some(b)] => std::str::from_utf8(&[a, b])
                        .ok()
                        .and_then(|d| u8::from_str_radix(d, 16).ok()),
                    _ => None,
                };
                bytes.extend(value);
            }
            Some(b'n') => bytes.push(b'\n'),
            Some(b't') => bytes.push(b'\t'),
            Some(b'r') => bytes.push(b'\r'),
            Some(b'e') => bytes.push(0x1b),
            Some(other) => bytes.push(other),
            None => {}
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// The saved networks, from `LIST_NETWORKS`: number and name.
pub fn saved(list: &str) -> Vec<(u32, String)> {
    list.lines()
        .filter_map(|line| {
            let mut fields = line.split('\t');
            let id = fields.next()?.parse().ok()?;
            Some((id, unescape(fields.next()?)))
        })
        .collect()
}

/// The names of the saved networks given up on for a while, from `LIST_NETWORKS`.
fn refused(list: &str) -> Vec<String> {
    list.lines()
        .filter(|line| line.contains("[TEMP-DISABLED]"))
        .filter_map(|line| line.split('\t').nth(1).map(unescape))
        .collect()
}

/// The network joined, from the reply to `STATUS`.
pub fn joined(status: &str) -> Option<String> {
    let field = |name: &str| {
        status
            .lines()
            .find_map(|line| line.strip_prefix(name)?.strip_prefix('='))
    };
    (field("wpa_state") == Some("COMPLETED"))
        .then(|| field("ssid").map(unescape))
        .flatten()
}

/// Puts together the replies to `STATUS`, `SCAN_RESULTS` and `LIST_NETWORKS`.
pub fn wifi(status: &str, scan: &str, list: &str) -> Wifi {
    let connected = joined(status);
    let known = saved(list);
    let failed = refused(list);
    let mut networks: Vec<Access> = scan
        .lines()
        .filter_map(|line| {
            // Address, frequency, signal, flags and name.
            let fields: Vec<&str> = line.split('\t').collect();
            let [_, _, signal, flags, name] = fields[..] else {
                return None;
            };
            let ssid = unescape(name);
            // A hidden network has no name to show.
            (!ssid.trim_matches('\0').is_empty()).then(|| Access {
                signal: signal.parse().unwrap_or(i32::MIN),
                security: security(flags),
                saved: known.iter().any(|(_, s)| *s == ssid),
                refused: failed.contains(&ssid),
                ssid,
            })
        })
        .collect();
    // One entry for a name, however many access points carry it: the strongest.
    networks.sort_by_key(|n| std::cmp::Reverse(n.signal));
    let mut seen = std::collections::HashSet::new();
    networks.retain(|n| seen.insert(n.ssid.clone()));
    Wifi {
        enabled: true,
        connected,
        networks,
    }
}

/// A password WPA accepts, and that can be written into a command.
pub fn acceptable(password: &str) -> bool {
    (8..=63).contains(&password.len()) && password.bytes().all(|b| (0x20..0x7f).contains(&b))
}

#[cfg(target_os = "linux")]
pub use control::Supplicant;

#[cfg(target_os = "linux")]
mod control {
    use super::*;
    use std::io;
    use std::os::unix::net::UnixDatagram;
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::time::Duration;

    const PROGRAM: &str = "/usr/sbin/wpa_supplicant";
    /// Where it listens, one socket for each interface.
    const SOCKETS: &str = "/run/rd/wpa";
    /// Where it answers to.
    const REPLIES: &str = "/run/rd/wpa-netd.sock";

    pub struct Supplicant {
        socket: PathBuf,
        refusals: std::cell::RefCell<super::Refusals>,
    }

    impl Supplicant {
        /// Starts `wpa_supplicant` on the interface, keeping the networks joined in `config`.
        /// It inherits this program's right to configure the network.
        pub fn start(interface: &str, config: &Path) -> io::Result<Self> {
            if !config.exists() {
                let text = format!("ctrl_interface={SOCKETS}\nupdate_config=1\n");
                std::fs::write(config, text)?;
            }
            let started = Command::new(PROGRAM)
                .args(["-B", "-Dnl80211", "-i", interface, "-c"])
                .arg(config)
                .status()?;
            // With `-B` it returns once it is listening, so a failure shows here.
            if !started.success() {
                return Err(io::Error::other(format!("wpa_supplicant: {started}")));
            }
            Ok(Self {
                socket: Path::new(SOCKETS).join(interface),
                refusals: Default::default(),
            })
        }

        fn ask(&self, command: &str) -> io::Result<String> {
            // A reply that came too late for an earlier command goes with its socket.
            let _ = std::fs::remove_file(REPLIES);
            let socket = UnixDatagram::bind(REPLIES)?;
            socket.set_read_timeout(Some(Duration::from_secs(2)))?;
            socket.connect(&self.socket)?;
            socket.send(command.as_bytes())?;
            let mut reply = vec![0; 16 * 1024];
            let length = socket.recv(&mut reply)?;
            reply.truncate(length);
            Ok(String::from_utf8_lossy(&reply).into_owned())
        }

        /// For a command that only succeeds or fails.
        fn tell(&self, command: &str) -> io::Result<()> {
            match self.ask(command)?.trim() {
                "OK" => Ok(()),
                // The words only, as a command may hold a password.
                reply => Err(io::Error::other(format!("Wi-Fi refused: {reply}"))),
            }
        }

        pub fn status(&self) -> io::Result<Wifi> {
            let scan = self.ask("SCAN_RESULTS")?;
            let mut found = wifi(&self.ask("STATUS")?, &scan, &self.ask("LIST_NETWORKS")?);
            self.refusals.borrow_mut().mark(&mut found);
            // Nothing has been looked for yet; it is ready for the next time of asking.
            if found.networks.is_empty() {
                self.scan()?;
            }
            Ok(found)
        }

        pub fn scan(&self) -> io::Result<()> {
            // It refuses while already scanning, which is just as good.
            self.ask("SCAN").map(drop)
        }

        pub fn disconnect(&self) -> io::Result<()> {
            self.tell("DISCONNECT")
        }

        pub fn reconnect(&self) -> io::Result<()> {
            self.tell("RECONNECT")
        }

        pub fn joined(&self) -> io::Result<Option<String>> {
            Ok(joined(&self.ask("STATUS")?))
        }

        /// The names of the networks kept.
        pub fn saved(&self) -> io::Result<Vec<String>> {
            let list = saved(&self.ask("LIST_NETWORKS")?);
            Ok(list.into_iter().map(|(_, name)| name).collect())
        }

        fn number(&self, ssid: &str) -> io::Result<Option<u32>> {
            let list = saved(&self.ask("LIST_NETWORKS")?);
            Ok(list.iter().find(|(_, s)| s == ssid).map(|(id, _)| *id))
        }

        /// Joins a network. A password replaces whatever was saved for it.
        pub fn join(&self, ssid: &str, password: Option<&str>) -> io::Result<()> {
            let old = self.number(ssid)?;
            match (old, password) {
                (Some(id), None) => self.select(id),
                _ => {
                    // As it was last seen to be protected.
                    let scan = self.ask("SCAN_RESULTS")?;
                    let seen = wifi("", &scan, "").networks;
                    let security = match (password, seen.iter().find(|n| n.ssid == ssid)) {
                        (None, _) => Security::Open,
                        (Some(_), Some(n)) if n.security != Security::Open => n.security,
                        _ => Security::Wpa2,
                    };
                    // One added by name has to go on being looked for by name.
                    let hidden = match old {
                        Some(id) => self.ask(&format!("GET_NETWORK {id} scan_ssid"))?.trim() == "1",
                        None => false,
                    };
                    self.create(ssid, security, password, hidden)
                }
            }
        }

        /// Keeps a network, in place of any of the same name, and joins it. A `hidden` one is
        /// asked for by name, as it does not say it is there.
        pub fn create(
            &self,
            ssid: &str,
            security: Security,
            password: Option<&str>,
            hidden: bool,
        ) -> io::Result<()> {
            if ssid.is_empty() || ssid.len() > 32 {
                return Err(io::Error::other("not the name of a network"));
            }
            let password = password.filter(|_| security != Security::Open);
            if security != Security::Open && !password.is_some_and(acceptable) {
                return Err(io::Error::other("a password is 8 to 63 characters"));
            }
            self.refusals.borrow_mut().clear(ssid);
            if let Some(id) = self.number(ssid)? {
                self.tell(&format!("REMOVE_NETWORK {id}"))?;
            }
            let id = self.ask("ADD_NETWORK")?;
            let id: u32 = id.trim().parse().map_err(|_| io::ErrorKind::InvalidData)?;
            // As hexadecimal, so that no name can be taken for anything else.
            let name: String = ssid.bytes().map(|b| format!("{b:02x}")).collect();
            self.tell(&format!("SET_NETWORK {id} ssid {name}"))?;
            if hidden {
                self.tell(&format!("SET_NETWORK {id} scan_ssid 1"))?;
            }
            for (key, value) in settings(security, password.unwrap_or_default()) {
                self.tell(&format!("SET_NETWORK {id} {key} {value}"))?;
            }
            self.select(id)
        }

        /// Leaves any other network for this one, then lets the others be used again later.
        fn select(&self, id: u32) -> io::Result<()> {
            self.tell(&format!("SELECT_NETWORK {id}"))?;
            self.tell("ENABLE_NETWORK all")?;
            self.tell("SAVE_CONFIG")
        }

        pub fn forget(&self, ssid: &str) -> io::Result<()> {
            self.refusals.borrow_mut().clear(ssid);
            if let Some(id) = self.number(ssid)? {
                self.tell(&format!("REMOVE_NETWORK {id}"))?;
                self.tell("SAVE_CONFIG")?;
            }
            Ok(())
        }
    }
}

/// The networks whose passwords did not work. `wpa_supplicant` says so only while it holds off
/// from one, which it does in turns, so it is remembered.
#[derive(Default)]
pub struct Refusals(std::collections::HashSet<String>);

impl Refusals {
    /// Adds what is said now, drops what has since been joined, and marks the rest.
    pub fn mark(&mut self, wifi: &mut Wifi) {
        let said = wifi.networks.iter().filter(|n| n.refused);
        self.0.extend(said.map(|n| n.ssid.clone()));
        if let Some(joined) = &wifi.connected {
            self.0.remove(joined);
        }
        for network in &mut wifi.networks {
            network.refused = self.0.contains(&network.ssid);
        }
    }

    /// The network has been forgotten, or given another password.
    pub fn clear(&mut self, ssid: &str) {
        self.0.remove(ssid);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_network_given_up_on_is_marked() {
        let scan = "header\naa\t2412\t-30\t[WPA2-PSK-CCMP][ESS]\tHome\n";
        let list = "header\n0\tHome\tany\t[TEMP-DISABLED]\n";
        assert!(wifi("", scan, list).networks[0].refused);
        let list = "header\n0\tHome\tany\t\n";
        assert!(!wifi("", scan, list).networks[0].refused);
    }

    #[test]
    fn a_refusal_is_remembered_until_the_password_changes() {
        let scan = "header\naa\t2412\t-30\t[WPA2-PSK-CCMP][ESS]\tHome\n";
        let marked = |refusals: &mut Refusals, status: &str, list: &str| {
            let mut found = wifi(status, scan, list);
            refusals.mark(&mut found);
            found.networks[0].refused
        };
        let (off, quiet) = (
            "header\n0\tHome\tany\t[TEMP-DISABLED]\n",
            "header\n0\tHome\tany\t\n",
        );
        let mut refusals = Refusals::default();
        assert!(marked(&mut refusals, "", off));
        assert!(marked(&mut refusals, "", quiet));
        refusals.clear("Home");
        assert!(!marked(&mut refusals, "", quiet));
        assert!(marked(&mut refusals, "", off));
        let joined = "ssid=Home\nwpa_state=COMPLETED\n";
        assert!(!marked(&mut refusals, joined, quiet));
    }

    #[test]
    fn replies_become_a_list_of_networks() {
        let status = "bssid=02:00:00:00:01:00\nssid=Home\nwpa_state=COMPLETED\n";
        let scan = "bssid / frequency / signal level / flags / ssid\n\
            aa\t2412\t-60\t[WPA2-PSK-CCMP][ESS]\tHome\n\
            bb\t2412\t-30\t[WPA2-PSK-CCMP][ESS]\tHome\n\
            cc\t2437\t-40\t[ESS]\tCaf\\xc3\\xa9\n\
            dd\t2437\t-20\t[ESS]\t\n";
        let list = "network id / ssid / bssid / flags\n0\tHome\tany\t[CURRENT]\n";
        let found = wifi(status, scan, list);
        assert_eq!(found.connected.as_deref(), Some("Home"));
        let names: Vec<_> = found.networks.iter().map(|n| n.ssid.as_str()).collect();
        assert_eq!(names, ["Home", "Caf\u{e9}"]);
        assert!(found.networks[0].saved);
        assert_eq!(found.networks[0].security, Security::Wpa2);
        assert_eq!(found.networks[0].signal, -30);
        assert!(!found.networks[1].saved);
        assert_eq!(found.networks[1].security, Security::Open);
    }

    #[test]
    fn a_network_is_joined_as_it_is_protected() {
        assert_eq!(security("[WPA2-PSK+SAE-CCMP][ESS]"), Security::Wpa2Wpa3);
        assert_eq!(security("[WPA2-SAE-CCMP][SAE-H2E][ESS]"), Security::Wpa3);
        let wpa3 = settings(Security::Wpa3, "rustdroid");
        assert!(wpa3.contains(&("key_mgmt", "SAE".into())));
        assert!(wpa3.contains(&("ieee80211w", "2".into())));
        assert_eq!(settings(Security::Open, ""), [("key_mgmt", "NONE".into())]);
    }

    #[test]
    fn only_usable_passwords_are_accepted() {
        assert!(acceptable("rustdroid"));
        assert!(!acceptable("short"));
        assert!(!acceptable("two\nlines-long"));
    }
}
