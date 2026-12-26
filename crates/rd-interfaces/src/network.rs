//! The `network` interface.

use super::*;

pub const NAME: &str = "rustdroid.network";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Interface {
    pub name: String,
    pub mac: String,
    pub mtu: u32,
    pub up: bool,
}

methods!("rustdroid.network" version 1 {
    Interfaces = 0 (()) -> Vec<Interface>;
});
