//! The `network` interface.

use super::*;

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

/// A Wi-Fi network in range.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Access {
    pub ssid: String,
    /// In dBm: nearer to zero is stronger.
    pub signal: i32,
    /// Whether it asks for a password.
    pub secured: bool,
    /// Whether it has been joined before, and so needs no password now.
    pub saved: bool,
    /// Whether joining it failed lately, as it does with a wrong password.
    pub refused: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wifi {
    /// The network joined, by name.
    pub connected: Option<String>,
    /// Strongest first.
    pub networks: Vec<Access>,
}

// Everything but `Interfaces` is for the system alone: which networks are in range says where
// the device is.
methods!("rustdroid.network" version 3 {
    Interfaces = 0 (()) -> Vec<Interface>;
    // Nothing, if the device has no Wi-Fi.
    Status = 1 (()) -> Option<Wifi>;
    Scan = 2 (()) -> ();
    // The name of the network, and its password unless it is open or saved.
    Join = 3 ((String, Option<String>)) -> ();
    Forget = 4 (String) -> ();
});
