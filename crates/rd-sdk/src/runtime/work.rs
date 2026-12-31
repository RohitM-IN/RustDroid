//! Doing the work left for later, as the system says there is some.

use super::{Session, installed, keep_state};
use crate::App;
use rd_interfaces::time::{self, FinishWork, TakeWork, WatchWork};
use rd_service::{Error, Watch, connect};

pub(super) struct Watched {
    /// Only applications leave work; the parts of the system are not to ask.
    watch: Option<Watch<WatchWork>>,
    seen: Option<u64>,
}

impl Watched {
    pub(super) fn new() -> Self {
        Self {
            watch: installed().then(Watch::new),
            seen: None,
        }
    }
}

fn call<M: rd_ipc_core::Method>(args: &M::Args) -> Result<M::Reply, Error> {
    Ok(connect(time::NAME)?.invoke::<M>(args)?)
}

impl<A: App> Session<'_, A> {
    /// Does what has become due. `true` if anything had.
    pub(super) fn do_work(&mut self) -> bool {
        let Some(watch) = &mut self.work.watch else {
            return false;
        };
        let version = watch.version();
        if version.is_none() || version == self.work.seen {
            return false;
        }
        self.work.seen = version;
        let due = call::<TakeWork>(&()).unwrap_or_default();
        for &id in &due {
            let done = self.app.work(id, &mut self.device);
            if let Err(error) = call::<FinishWork>(&(id, done)) {
                println!("[APP] cannot say work is finished: {error}");
            }
        }
        // It may be stopped before it is next on screen.
        if !due.is_empty() && !self.visible {
            keep_state(self.app.save().unwrap_or_default());
        }
        !due.is_empty()
    }
}
