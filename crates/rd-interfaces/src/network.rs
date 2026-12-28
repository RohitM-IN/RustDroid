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

methods!("rustdroid.network" version 2 {
    Interfaces = 0 (()) -> Vec<Interface>;
});
