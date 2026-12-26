//! The `log` interface.

use super::*;

pub const NAME: &str = "rustdroid.log";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Level {
    Info,
    Warn,
    Error,
}

methods!("rustdroid.log" version 1 {
    Write = 0 ((Level, String)) -> ();
});
