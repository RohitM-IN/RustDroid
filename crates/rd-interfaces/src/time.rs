//! The `time` interface: waking an application at a time it asks for, and doing work it leaves
//! for later. Every method is about the calling application's own, except `CancelAll`.

use super::*;

pub const NAME: &str = "rustdroid.time";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Alarm {
    pub id: u32,
    /// Milliseconds since 1970.
    pub at: u64,
}

/// Work to be done without the application on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Work {
    /// The application's own number for it.
    pub id: u32,
    /// Milliseconds from now before it is first done.
    pub after: u64,
    /// Milliseconds between one time and the next; zero for once.
    pub every: u64,
    /// Whether it needs a network, and external power.
    pub network: bool,
    pub charging: bool,
}

methods!("rustdroid.time" version 3 {
    // Sets the alarm of this ID, replacing one already set: the ID, then when it goes off.
    Set = 0 ((u32, u64)) -> ();
    Cancel = 1 (u32) -> ();
    List = 2 (()) -> Vec<Alarm>;
    // The IDs of those that have gone off since last asked.
    TakeFired = 3 (()) -> Vec<u32>;
    // Drops every alarm and all the work of the application with this ID, as force stopping it
    // does. Only the application manager may say.
    CancelAll = 4 (String) -> ();
    // Leaves work to be done, replacing what had its ID.
    Schedule = 5 (Work) -> ();
    CancelWork = 6 (u32) -> ();
    // The IDs of the work to do now.
    TakeWork = 7 (()) -> Vec<u32>;
    // One of those is finished: its ID, and whether it was done. If not, it is tried again.
    FinishWork = 8 ((u32, bool)) -> ();
    // A number that differs when there may be work to take. Subscribed to.
    WatchWork = 9 (()) -> u64;
    // When the next alarm of any application goes off, for the status bar. Only it may ask.
    Next = 10 (()) -> Option<u64>;
});
