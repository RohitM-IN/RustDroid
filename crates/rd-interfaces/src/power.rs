//! The `power` interface. Open to every application.

use super::*;

pub const NAME: &str = "rustdroid.power";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Battery {
    /// Charge left, out of 100.
    pub percent: u8,
    pub charging: bool,
    /// Whether it is on external power, charging or full.
    pub plugged: bool,
}

methods!("rustdroid.power" version 1 {
    Status = 0 (()) -> Option<Battery>;
});
