//! Wi-Fi, through the control socket of `wpa_supplicant`: short text commands and replies.

use rd_interfaces::network::{Access, Wifi};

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
                secured: ["WPA", "WEP", "SAE"].iter().any(|f| flags.contains(f)),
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
            let found = wifi(&self.ask("STATUS")?, &scan, &self.ask("LIST_NETWORKS")?);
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
            if ssid.is_empty() || ssid.len() > 32 {
                return Err(io::Error::other("not the name of a network"));
            }
            if password.is_some_and(|p| !acceptable(p)) {
                return Err(io::Error::other("a password is 8 to 63 characters"));
            }
            let old = self.number(ssid)?;
            let id = match (old, password) {
                (Some(id), None) => id,
                _ => {
                    if let Some(id) = old {
                        self.tell(&format!("REMOVE_NETWORK {id}"))?;
                    }
                    let id = self.ask("ADD_NETWORK")?;
                    let id: u32 = id.trim().parse().map_err(|_| io::ErrorKind::InvalidData)?;
                    // As hexadecimal, so that no name can be taken for anything else.
                    let name: String = ssid.bytes().map(|b| format!("{b:02x}")).collect();
                    self.tell(&format!("SET_NETWORK {id} ssid {name}"))?;
                    match password {
                        Some(p) => self.tell(&format!("SET_NETWORK {id} psk \"{p}\""))?,
                        None => self.tell(&format!("SET_NETWORK {id} key_mgmt NONE"))?,
                    }
                    id
                }
            };
            // Leaves any other for this one, then lets the others be used again later.
            self.tell(&format!("SELECT_NETWORK {id}"))?;
            self.tell("ENABLE_NETWORK all")?;
            self.tell("SAVE_CONFIG")
        }

        pub fn forget(&self, ssid: &str) -> io::Result<()> {
            if let Some(id) = self.number(ssid)? {
                self.tell(&format!("REMOVE_NETWORK {id}"))?;
                self.tell("SAVE_CONFIG")?;
            }
            Ok(())
        }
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
        assert!(found.networks[0].saved && found.networks[0].secured);
        assert_eq!(found.networks[0].signal, -30);
        assert!(!found.networks[1].saved && !found.networks[1].secured);
    }

    #[test]
    fn only_usable_passwords_are_accepted() {
        assert!(acceptable("rustdroid"));
        assert!(!acceptable("short"));
        assert!(!acceptable("two\nlines-long"));
    }
}
