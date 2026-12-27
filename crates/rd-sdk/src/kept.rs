//! Connections to services asked of often, kept between calls.

use rd_service::{Client, ClientError, Error, connect};
use std::cell::RefCell;
use std::os::fd::BorrowedFd;

pub(crate) struct Kept {
    name: &'static str,
    client: RefCell<Option<Client>>,
}

impl Kept {
    pub(crate) const fn new(name: &'static str) -> Self {
        Self {
            name,
            client: RefCell::new(None),
        }
    }

    /// Calls over the kept connection, or a new one if that has gone. So everything asked
    /// this way must be safe to ask twice.
    pub(crate) fn call<M: rd_ipc_core::Method>(
        &self,
        args: &M::Args,
        files: &[BorrowedFd<'_>],
    ) -> Result<M::Reply, Error> {
        let mut kept = self.client.borrow_mut();
        if let Some(client) = kept.as_mut() {
            match client.invoke_with_files::<M>(args, files) {
                Ok(reply) => return Ok(reply),
                // Answered, and refused: the connection is as good as before.
                Err(error @ ClientError::Call(_)) => return Err(error.into()),
                // Closed for being idle, or the service was restarted.
                Err(_) => *kept = None,
            }
        }
        let client = kept.insert(connect(self.name)?);
        Ok(client.invoke_with_files::<M>(args, files)?)
    }
}
