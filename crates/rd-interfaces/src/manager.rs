//! The service manager. It listens on a fixed socket; everything else is looked up through it.

use super::*;

pub const NAME: &str = "rustdroid.manager";
pub const SOCKET: &str = "servicemanager.sock";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Registration {
    pub name: String,
    /// Socket file name inside the runtime directory.
    pub socket: String,
}

methods!("rustdroid.manager" version 1 {
    Register = 0 (Registration) -> ();
    Lookup = 1 (String) -> Option<String>;
    List = 2 (()) -> Vec<String>;
});
