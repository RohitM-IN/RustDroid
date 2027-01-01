//! What the hardware services share, and what they do beyond their hardware traits.

#[cfg(target_os = "linux")]
mod connect;
pub mod dhcp;
#[cfg(target_os = "linux")]
mod player;
#[cfg(target_os = "linux")]
mod privilege;
pub mod recording;
pub mod setups;
#[cfg(target_os = "linux")]
mod sound;
pub mod wifi;
#[cfg(target_os = "linux")]
pub use connect::{Current, Wanted, keep_connected};
#[cfg(target_os = "linux")]
pub use player::Player;
#[cfg(target_os = "linux")]
pub use privilege::keep_network;
#[cfg(target_os = "linux")]
pub use sound::Sound;

use rd_ipc_core::CallError;
use std::io;

pub fn hardware_error(error: io::Error) -> CallError {
    CallError::Failed(error.to_string())
}

/// Lets the system through, and an application the user has allowed. If that cannot be
/// established, the application is refused.
#[cfg(target_os = "linux")]
pub fn allow(uid: u32, permission: &str) -> Result<(), CallError> {
    use rd_interfaces::permissions::{Check, NAME};

    let allowed = rd_service::is_system(uid)
        || rd_service::connect(NAME)
            .and_then(|mut c| Ok(c.invoke::<Check>(&(uid, permission.to_owned()))?))
            .unwrap_or(false);
    if allowed {
        Ok(())
    } else {
        Err(CallError::PermissionDenied)
    }
}
