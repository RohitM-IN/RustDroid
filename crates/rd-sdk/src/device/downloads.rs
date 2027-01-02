//! Files fetched into the shared `Download` folder, whether or not this application goes on
//! running. The user sees how far each has got in a notification, and can stop it there.

use crate::{Device, Download};
use rd_interfaces::downloads::{self, Cancel, Enqueue, List};
use rd_service::{Error, connect};

fn call<M: rd_ipc_core::Method>(args: &M::Args) -> Result<M::Reply, Error> {
    Ok(connect(downloads::NAME)?.invoke::<M>(args)?)
}

impl Device {
    /// Downloads an `http` or `https` address to a file of this `name`, or to one named after
    /// the address if it is empty. Needs `internet = true` in the manifest. Returns the
    /// download's number, or `None` if it was not taken.
    pub fn download(&mut self, url: &str, name: &str) -> Option<u32> {
        call::<Enqueue>(&(url.to_owned(), name.to_owned())).ok()
    }

    /// This application's downloads, oldest first. `None` if the system could not be asked.
    pub fn downloads(&mut self) -> Option<Vec<Download>> {
        call::<List>(&()).ok()
    }

    /// Stops one, or forgets a finished one and leaves its file. `false` if that failed.
    pub fn cancel_download(&mut self, id: u32) -> bool {
        call::<Cancel>(&id).is_ok()
    }
}
