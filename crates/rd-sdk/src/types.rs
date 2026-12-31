//! What the system tells an application, as values.

use std::time::Duration;

/// Work to leave with the system: see [`crate::Device::schedule`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Work {
    /// The application's own number for it.
    pub id: u32,
    /// How long from now before it is first done.
    pub after: Duration,
    /// How often it is done again. The system does nothing oftener than every 15 minutes.
    pub every: Option<Duration>,
    /// Whether it waits for a network, and for external power.
    pub network: bool,
    pub charging: bool,
}

impl Work {
    /// Done once, as soon as can be, needing nothing.
    pub fn new(id: u32) -> Self {
        Self {
            id,
            after: Duration::ZERO,
            every: None,
            network: false,
            charging: false,
        }
    }

    pub fn after(self, after: Duration) -> Self {
        Self { after, ..self }
    }

    pub fn every(self, every: Duration) -> Self {
        let every = Some(every);
        Self { every, ..self }
    }

    pub fn needs_network(self) -> Self {
        Self {
            network: true,
            ..self
        }
    }

    pub fn needs_charging(self) -> Self {
        Self {
            charging: true,
            ..self
        }
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn written(self) -> rd_interfaces::time::Work {
        rd_interfaces::time::Work {
            id: self.id,
            after: self.after.as_millis() as u64,
            every: self.every.map_or(0, |every| every.as_millis() as u64),
            network: self.network,
            charging: self.charging,
        }
    }
}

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
