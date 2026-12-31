//! What the system tells an application, as values.

use std::time::Duration;

/// What any application may know about the device.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct System {
    /// The system's name and version.
    pub os: String,
    pub kernel: String,
    /// The kind of processor, and how many of them.
    pub arch: String,
    pub processors: usize,
    pub memory_total: u64,
    pub memory_free: u64,
    /// Time since the device started.
    pub uptime: Duration,
}

/// What the user can allow an application. It must be listed in the manifest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Permission {
    NetworkState,
    StorageInfo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    Granted,
    /// Not allowed. Asking again may do nothing, if the user has refused for good.
    Refused,
    /// The question is on screen.
    Asking,
    /// Not decided; asking will put the question.
    NotAsked,
}

/// How asking the user for a file went: see [`crate::Device::chosen`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Chosen {
    /// A copy of the file the user chose, kept until the next one, and what it is called.
    Opened {
        path: std::path::PathBuf,
        name: String,
    },
    /// Kept where the user chose, under this name.
    Saved(String),
    Cancelled,
    Failed,
}
