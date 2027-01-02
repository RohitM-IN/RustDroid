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

/// Part of what a crash report will say. It is kept in memory, and thrown away unless the
/// program that sent it crashes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Trace {
    /// The version of the application.
    Version(u32),
    /// It gave up: where in its source, what it said if that was written there, and the stack.
    Panic {
        file: String,
        line: u32,
        column: u32,
        message: Option<String>,
        stack: Vec<String>,
    },
    /// An error it caught: its type, which of its kind it was, what caused it, and the stack.
    Caught {
        kind: String,
        which: String,
        causes: Vec<String>,
        stack: Vec<String>,
    },
}

methods!("rustdroid.log" version 2 {
    Write = 0 ((Level, String)) -> ();
    // Only init, which runs as root, may say that something crashed.
    Crashed = 1 (Exit) -> ();
    // Newest first, those older than the given sequence number. An empty page is the end.
    Read = 2 ((Kind, Option<u64>)) -> Vec<Record>;
    // What a program says about itself: a caught error to report, or what goes into its report
    // if it crashes. Open to
    // applications, which may call nothing else here.
    Note = 3 (Trace) -> ();
});
