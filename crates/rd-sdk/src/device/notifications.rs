//! Telling the user something, though this application is not on screen.

use crate::Device;
use rd_interfaces::notifications::{self, Cancel, Post};
use rd_service::{Error, connect};

fn call<M: rd_ipc_core::Method>(args: &M::Args) -> Result<M::Reply, Error> {
    Ok(connect(notifications::NAME)?.invoke::<M>(args)?)
}

impl Device {
    /// Shows a notification, replacing the one with this `id`. An application may have 8.
    /// `false` if it is not shown, as when the user has turned this application's off.
    pub fn notify(&mut self, id: u32, title: &str, text: &str) -> bool {
        call::<Post>(&(id, title.to_owned(), text.to_owned())).is_ok()
    }

    /// Takes one back. `false` if the system could not be asked.
    pub fn cancel_notification(&mut self, id: u32) -> bool {
        call::<Cancel>(&id).is_ok()
    }
}
