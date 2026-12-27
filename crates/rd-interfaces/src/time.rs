//! The `time` interface: waking an application at a time it asks for. Every method is about the
//! calling application's own alarms, except `CancelAll`.

use super::*;

pub const NAME: &str = "rustdroid.time";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Alarm {
    pub id: u32,
    /// Milliseconds since 1970.
    pub at: u64,
}

methods!("rustdroid.time" version 1 {
    // Sets the alarm of this ID, replacing one already set: the ID, then when it goes off.
    Set = 0 ((u32, u64)) -> ();
    Cancel = 1 (u32) -> ();
    List = 2 (()) -> Vec<Alarm>;
    // The IDs of those that have gone off since last asked.
    TakeFired = 3 (()) -> Vec<u32>;
    // Drops every alarm of the application with this ID, as force stopping it does. Only the
    // application manager may say.
    CancelAll = 4 (String) -> ();
});
