//! The media library: the pictures and sounds among the shared files, with their details and
//! thumbnails. For applications let into the shared folder.
//!
//! [`Watch`] gives a version that differs after every change. [`List`] gives one kind a page at a
//! time. A file is listed as soon as it is found, and its details follow once it has been read.

use super::*;

pub const NAME: &str = "rustdroid.media";

/// The longest side of a thumbnail, in pixels.
pub const THUMBNAIL: u32 = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Picture,
    Sound,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Details {
    /// Not read yet, or not readable.
    Unknown,
    Picture {
        width: u32,
        height: u32,
    },
    Sound {
        /// Empty where the file does not say.
        artist: String,
        album: String,
        /// 0 where the file does not say.
        duration_ms: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    /// As applications see it, such as `/shared/song.mp3`.
    pub path: String,
    pub size: u64,
    /// Seconds since 1970.
    pub changed: u64,
    /// What the file says it is called, or else its name without the ending.
    pub title: String,
    pub details: Details,
}

/// What asking for a thumbnail gave.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Small {
    /// Written into the memory file.
    Written,
    /// There is none, and reading the file again would not give one.
    None,
    /// The library does not hold the file, perhaps because it has only just been made.
    Unknown,
}

/// Part of one kind, which is too large for one reply.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Page {
    pub version: u64,
    pub items: Vec<Item>,
    /// Where the next part begins, if there is more.
    pub next: Option<u32>,
}

methods!("rustdroid.media" version 1 {
    // Subscribes to the version, which differs whenever anything in the library has changed.
    Watch = 0 (()) -> u64;
    // The items of a kind from a position on.
    List = 1 ((Kind, u32)) -> Page;
    // Writes the thumbnail of the file at this path, as a JPEG, into the memory file sent with the
    // call, if it says it has written one.
    Thumbnail = 2 (String) -> Small;
});
