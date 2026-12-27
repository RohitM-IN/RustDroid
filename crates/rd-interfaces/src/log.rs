//! The `log` interface.

use super::*;

pub const NAME: &str = "rustdroid.log";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Level {
    Info,
    Warn,
    Error,
}

/// The two histories the log keeps. Crashes are apart, so that chatter cannot push them out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Log,
    Crash,
}

/// A record as kept. `pid` and `uid` are the writer's, or in a crash those of what ended.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    /// Rises with every record, also across restarts.
    pub sequence: u64,
    /// Milliseconds since 1970 by the clock of the time, which may have been wrong.
    pub time_ms: u64,
    pub level: Level,
    pub pid: u32,
    pub uid: u32,
    pub message: String,
}

/// A service or application that ended when it should not have.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Exit {
    pub name: String,
    pub pid: u32,
    pub uid: u32,
    pub reason: String,
}

methods!("rustdroid.log" version 1 {
    Write = 0 ((Level, String)) -> ();
    // Only init, which runs as root, may say that something crashed.
    Crashed = 1 (Exit) -> ();
    // Newest first, those older than the given sequence number. An empty page is the end.
    Read = 2 ((Kind, Option<u64>)) -> Vec<Record>;
});
