//! Virtual devices with two system slots (see README.md).

mod device;
mod state;

pub use device::Device;
pub use state::{Slot, State};
