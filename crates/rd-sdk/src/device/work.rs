//! Work done later, without the application on screen, even if the system has stopped it.

use crate::{Device, Work};
use rd_interfaces::time::{self, CancelWork, Schedule};
use rd_service::{Error, connect};

fn call<M: rd_ipc_core::Method>(args: &M::Args) -> Result<M::Reply, Error> {
    Ok(connect(time::NAME)?.invoke::<M>(args)?)
}

impl Device {
    /// Leaves work for [`crate::App::work`] to do, replacing what had its ID. An application may
    /// have 16. `false` if it could not be left.
    pub fn schedule(&mut self, work: Work) -> bool {
        call::<Schedule>(&work.written()).is_ok()
    }

    /// `false` if the system could not be asked. Work that was not left counts as cancelled.
    pub fn cancel_work(&mut self, id: u32) -> bool {
        call::<CancelWork>(&id).is_ok()
    }
}
