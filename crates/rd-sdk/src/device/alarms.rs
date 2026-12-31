//! Being opened at a chosen time, even after the system has stopped the application.

use crate::Device;
use rd_interfaces::apps;
use rd_interfaces::time::{self, Cancel, List, Set, TakeFired};
use rd_service::{Error, connect};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Over a connection of its own: alarms are seldom asked about.
fn call<M: rd_ipc_core::Method>(args: &M::Args) -> Result<M::Reply, Error> {
    Ok(connect(time::NAME)?.invoke::<M>(args)?)
}

impl Device {
    /// Has this application opened at `at`, replacing any alarm it had with this `id`. An
    /// application may have 16. `false` if it could not be set.
    pub fn set_alarm(&mut self, id: u32, at: SystemTime) -> bool {
        let after = at.duration_since(UNIX_EPOCH).unwrap_or_default();
        call::<Set>(&(id, after.as_millis() as u64)).is_ok()
    }

    /// `false` if the system could not be asked. One that was not set counts as cancelled.
    pub fn cancel_alarm(&mut self, id: u32) -> bool {
        call::<Cancel>(&id).is_ok()
    }

    /// The ID and time of each alarm this application has. `None` if they cannot be asked.
    pub fn alarms(&mut self) -> Option<Vec<(u32, SystemTime)>> {
        let found = call::<List>(&()).ok()?.into_iter();
        let at = |ms| UNIX_EPOCH + Duration::from_millis(ms);
        Some(found.map(|a| (a.id, at(a.at))).collect())
    }

    /// The IDs of the alarms that have gone off since this was last asked. Ask in
    /// [`crate::App::start`] and when coming on screen, to learn why.
    pub fn fired_alarms(&mut self) -> Vec<u32> {
        call::<TakeFired>(&()).unwrap_or_default()
    }
}

impl Device {
    /// Shows this application over the lock screen, or stops doing so: for an alarm that is
    /// ringing. Only the system's Clock may, while on screen. `false` if refused.
    pub fn show_over_lock(&mut self, on: bool) -> bool {
        let apps = connect(apps::NAME);
        apps.is_ok_and(|mut apps| apps.invoke::<apps::OverLock>(&on).is_ok())
    }
}
