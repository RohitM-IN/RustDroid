//! Error mapping of the hardware services.

use rd_ipc_core::CallError;
use std::io;

pub fn hardware_error(error: io::Error) -> CallError {
    CallError::Failed(error.to_string())
}
