//! The file picker, "Open" and "Save to": the user's choice gives an application one file, or
//! a place for one. The application needs no access to the shared files, and gets none.
//!
//! Only the application on screen may ask. It sends a file of its own with the call, which is
//! written or read once the user has chosen, and then asks [`Outcome`] how it went.

use super::*;

pub const NAME: &str = "rustdroid.picker";

/// The most file name endings one request may narrow the choice to.
pub const ENDINGS: usize = 8;
/// The longest name a file may be saved as, in bytes.
pub const LONGEST_NAME: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Choice {
    /// The user has not finished, or the file is still being copied.
    Waiting,
    /// The file has been copied: its name, or the one it was saved under.
    Done(String),
    Cancelled,
    Failed,
}

methods!("rustdroid.picker" version 1 {
    // Lets the user choose a file, which is copied into the empty one sent with the call. Only
    // files with one of these endings are offered; any if there are none.
    Open = 0 (Vec<String>) -> u64;
    // Lets the user choose where to keep a copy of the file sent with the call, under this name
    // or the next one free.
    Save = 1 (String) -> u64;
    // How the caller's request stands. Anything but `Waiting` is given once.
    Outcome = 2 (u64) -> Choice;
});
