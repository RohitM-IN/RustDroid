//! IPC interface definitions shared by servers and clients.
//!
//! Changing the shape of a method's types requires a new interface version.

use rd_ipc_core::Method;
use serde::{Deserialize, Serialize};

macro_rules! methods {
    ($interface:literal version $version:literal { $($name:ident = $id:literal ($args:ty) -> $reply:ty;)+ }) => {
        $(
            pub struct $name;
            impl Method for $name {
                const INTERFACE: &'static str = $interface;
                const VERSION: u16 = $version;
                const ID: u16 = $id;
                type Args = $args;
                type Reply = $reply;
            }
        )+
    };
}

/// The service manager. It listens on a fixed socket; everything else is looked up through it.
pub mod manager {
    use super::*;

    pub const NAME: &str = "rustdroid.manager";
    pub const SOCKET: &str = "servicemanager.sock";

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct Registration {
        pub name: String,
        /// Socket file name inside the runtime directory.
        pub socket: String,
    }

    methods!("rustdroid.manager" version 1 {
        Register = 0 (Registration) -> ();
        Lookup = 1 (String) -> Option<String>;
        List = 2 (()) -> Vec<String>;
    });
}

pub mod log {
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
}

pub mod config {
    use super::*;

    pub const NAME: &str = "rustdroid.config";

    /// `dark` or `light`. The one setting applications may read, so that they can match.
    pub const THEME: &str = "ui.theme";

    methods!("rustdroid.config" version 1 {
        Get = 0 (String) -> Option<String>;
        Set = 1 ((String, String)) -> ();
    });
}

pub mod events {
    use super::*;

    pub const NAME: &str = "rustdroid.events";

    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    pub struct Event {
        /// Increases by one with every event published, across all topics.
        pub sequence: u64,
        pub topic: String,
        /// UID of the publisher, as reported by the kernel.
        pub publisher: u32,
        pub payload: Vec<u8>,
    }

    methods!("rustdroid.events" version 3 {
        Publish = 0 ((String, Vec<u8>)) -> u64;
        // Events on a topic after a sequence number, oldest first, a few at a time.
        Since = 1 ((String, u64)) -> Vec<Event>;
    });
}

pub mod hello {
    use super::*;

    pub const NAME: &str = "rustdroid.hello";

    methods!("rustdroid.hello" version 1 {
        Greet = 0 (String) -> String;
    });
}

/// Windows. Served by the compositor, which owns the screen and the input devices.
pub mod window {
    use super::*;

    pub const NAME: &str = "rustdroid.window";

    /// Where a surface is on screen. Its buffers have this size.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub struct Placement {
        pub x: u32,
        pub y: u32,
        pub width: u32,
        pub height: u32,
    }

    impl Placement {
        /// The part two areas share.
        pub fn intersect(&self, other: &Self) -> Option<Self> {
            let x = self.x.max(other.x);
            let y = self.y.max(other.y);
            let right =
                (self.x.saturating_add(self.width)).min(other.x.saturating_add(other.width));
            let bottom =
                (self.y.saturating_add(self.height)).min(other.y.saturating_add(other.height));
            (right > x && bottom > y).then(|| Self {
                x,
                y,
                width: right - x,
                height: bottom - y,
            })
        }
    }

    /// Input reaches only the surface it is meant for. Variant order is part of the wire format.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum Event {
        Focus {
            surface: u32,
            focused: bool,
        },
        /// The pointer or a finger, relative to the surface. A release may be outside it.
        Button {
            surface: u32,
            x: i32,
            y: i32,
            pressed: bool,
        },
        /// A keyboard key. `value` is 0 released, 1 pressed, 2 repeating.
        Key {
            surface: u32,
            code: u16,
            value: i32,
        },
        /// The pointer moving while pressed on the surface. A client that lags misses positions.
        Motion {
            surface: u32,
            x: i32,
            y: i32,
        },
        /// The surface came onto the screen or left it.
        Visible {
            surface: u32,
            visible: bool,
        },
    }

    /// The bottom of the screen belongs to the system bar, which covers whatever is there.
    pub const BAR_HEIGHT: u32 = 72;

    methods!("rustdroid.window" version 4 {
        // Screen width and height.
        Info = 0 (()) -> (u32, u32);
        Create = 1 (Placement) -> u32;
        // Shows an area of the surface, read from the buffer sent with the call.
        Commit = 2 ((u32, Placement)) -> ();
        Destroy = 3 (u32) -> ();
        // Every waiting event, oldest first. Waits a while if there is none.
        NextEvents = 4 (()) -> Vec<Event>;
        // Which application's surfaces are on screen. Only the application manager may say.
        SetForeground = 5 (Option<u32>) -> ();
        // As `NextEvents`, without waiting. For a client that is animating.
        Poll = 6 (()) -> Vec<Event>;
    });
}

pub mod storage {
    use super::*;

    pub const NAME: &str = "rustdroid.storage";

    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    pub struct Volume {
        pub mount_point: String,
        pub total_bytes: u64,
        pub available_bytes: u64,
    }

    methods!("rustdroid.storage" version 1 {
        Volumes = 0 (()) -> Vec<Volume>;
    });
}

pub mod network {
    use super::*;

    pub const NAME: &str = "rustdroid.network";

    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    pub struct Interface {
        pub name: String,
        pub mac: String,
        pub mtu: u32,
        pub up: bool,
    }

    methods!("rustdroid.network" version 1 {
        Interfaces = 0 (()) -> Vec<Interface>;
    });
}

pub mod packages {
    use super::*;

    pub const NAME: &str = "rustdroid.packages";

    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    pub struct Installed {
        pub id: String,
        pub name: String,
        pub version: u32,
        /// The user it runs as.
        pub uid: u32,
        /// What it may ask the user for.
        pub permissions: Vec<String>,
        /// It came with the system image, and cannot be removed.
        pub system: bool,
    }

    methods!("rustdroid.packages" version 2 {
        // Installs or updates from the package file sent with the call.
        Install = 0 (()) -> Installed;
        Remove = 1 (String) -> ();
        List = 2 (()) -> Vec<Installed>;
    });
}

pub mod apps {
    use super::*;

    pub const NAME: &str = "rustdroid.apps";

    /// Settings, which is part of the system and listed with the installed applications.
    pub const SETTINGS: &str = "settings";

    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    pub struct App {
        pub id: String,
        pub name: String,
    }

    methods!("rustdroid.apps" version 3 {
        Open = 0 (String) -> ();
        Home = 1 (()) -> ();
        List = 2 (()) -> Vec<App>;
        // The application on screen.
        Current = 3 (()) -> Option<String>;
        // Force stop.
        Stop = 4 (String) -> ();
    });
}

pub mod permissions {
    use super::*;

    pub const NAME: &str = "rustdroid.permissions";

    /// As written in a manifest.
    pub const NETWORK_STATE: &str = "network-state";
    pub const STORAGE_INFO: &str = "storage-info";

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum State {
        Granted,
        /// Allowed until a while after the application leaves the screen.
        Once,
        Denied,
        /// The user has not said.
        Undecided,
        /// The question is on screen; the answer will follow.
        Asking,
    }

    /// What the dialog offers.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum Answer {
        Always,
        Once,
        Deny,
    }

    /// What Settings offers.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum Choice {
        Allow,
        Ask,
        Deny,
    }

    /// A question for the user.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    pub struct Ask {
        pub uid: u32,
        pub id: String,
        pub name: String,
        pub permission: String,
    }

    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    pub struct AppPermissions {
        pub uid: u32,
        pub id: String,
        pub name: String,
        pub permissions: Vec<(String, State)>,
    }

    methods!("rustdroid.permissions" version 2 {
        // The caller's own, asking the user unless they have refused for good.
        Request = 0 (String) -> State;
        // Whether a user holds a permission. For services.
        Check = 1 ((u32, String)) -> bool;
        // The open question, once it differs from the one given. Waits a while for that.
        Wait = 2 (Option<Ask>) -> Option<Ask>;
        // The dialog's answer to the open question.
        Decide = 3 ((u32, String, Answer)) -> ();
        List = 4 (()) -> Vec<AppPermissions>;
        // The caller's own, without asking anyone.
        Status = 5 (String) -> State;
        Set = 6 ((u32, String, Choice)) -> ();
    });
}

/// What init does for the application manager. It has a socket of its own, which only that
/// manager and root may open.
pub mod init {
    use super::*;

    pub const SOCKET: &str = "init.sock";

    methods!("rustdroid.init" version 1 {
        // Starts an installed application, or finds it running. Returns its user.
        Start = 0 (String) -> u32;
        Stop = 1 (String) -> ();
        Running = 2 (()) -> Vec<String>;
    });
}

/// User IDs of the system services. Applications will start at [`ids::FIRST_APP`].
pub mod ids {
    /// Primary group of every system service; it may create sockets in the runtime directory.
    pub const SERVICE_GROUP: u32 = 900;
    pub const MANAGER: u32 = 900;
    pub const LOG: u32 = 901;
    pub const CONFIG: u32 = 902;
    pub const EVENTS: u32 = 903;
    pub const HELLO: u32 = 904;
    pub const PROBE: u32 = 905;
    pub const COMPOSITOR: u32 = 906;
    pub const STORAGE: u32 = 908;
    pub const NETWORK: u32 = 909;
    pub const LAUNCHER: u32 = 910;
    pub const SETTINGS: u32 = 911;
    pub const PACKAGES: u32 = 912;
    pub const APPS: u32 = 913;
    pub const BAR: u32 = 914;
    pub const PERMISSIONS: u32 = 915;
    pub const DIALOG: u32 = 916;
    pub const FIRST_APP: u32 = 10_000;
    /// Installed applications start here; those below are shipped with the system.
    pub const FIRST_INSTALLED: u32 = 10_100;

    pub fn is_system(uid: u32) -> bool {
        uid == 0 || (MANAGER..1000).contains(&uid)
    }

    /// The only user, besides root, that may register a service name.
    pub fn owner(name: &str) -> Option<u32> {
        match name {
            super::log::NAME => Some(LOG),
            super::config::NAME => Some(CONFIG),
            super::events::NAME => Some(EVENTS),
            super::hello::NAME => Some(HELLO),
            super::window::NAME => Some(COMPOSITOR),
            super::storage::NAME => Some(STORAGE),
            super::network::NAME => Some(NETWORK),
            super::packages::NAME => Some(PACKAGES),
            super::apps::NAME => Some(APPS),
            super::permissions::NAME => Some(PERMISSIONS),
            _ => None,
        }
    }
}
