//! The `storage` interface.

use super::*;

pub const NAME: &str = "rustdroid.storage";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Volume {
    pub mount_point: String,
    pub total_bytes: u64,
    pub available_bytes: u64,
}

methods!("rustdroid.storage" version 1 {
    Volumes = 0 (()) -> Vec<Volume>;
});
