//! What a service tells its subscribers: a version number, which differs after every change.
//! Nothing queues up, so a slow subscriber is told only of the latest.

use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

#[derive(Debug, Clone, Default)]
pub struct Changes(Arc<(Mutex<u64>, Condvar)>);

impl Changes {
    /// Give a version that a restarted service will not repeat.
    pub fn new(version: u64) -> Self {
        Self(Arc::new((Mutex::new(version), Condvar::new())))
    }

    pub fn version(&self) -> u64 {
        *self.0.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Tells the subscribers, if this differs from what they were last told.
    pub fn set(&self, version: u64) {
        *self.0.0.lock().unwrap_or_else(PoisonError::into_inner) = version;
        self.0.1.notify_all();
    }

    pub fn changed(&self) {
        let mut version = self.0.0.lock().unwrap_or_else(PoisonError::into_inner);
        *version = version.wrapping_add(1);
        self.0.1.notify_all();
    }

    /// The version, once it is not `known` or `longest` has passed.
    pub(crate) fn after(&self, known: u64, longest: Duration) -> u64 {
        let version = self.0.0.lock().unwrap_or_else(PoisonError::into_inner);
        let (version, _) = self
            .0
            .1
            .wait_timeout_while(version, longest, |version| *version == known)
            .unwrap_or_else(PoisonError::into_inner);
        *version
    }
}
