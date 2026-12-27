//! The index of the files applications share, kept up to date as they change.

use super::*;

pub const NAME: &str = "rustdroid.index";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// As applications see it, such as `/shared/notes.txt`.
    pub path: String,
    pub folder: bool,
    pub size: u64,
    /// Seconds since 1970.
    pub changed: u64,
}

/// Part of the index, which is too large for one reply.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Page {
    pub version: u64,
    pub entries: Vec<Entry>,
    /// Where the next part begins, if there is more.
    pub next: Option<u32>,
}

methods!("rustdroid.index" version 1 {
    // Subscribes to the version, which differs whenever anything indexed has changed.
    Watch = 0 (()) -> u64;
    // The entries from this position on.
    List = 1 (u32) -> Page;
});
