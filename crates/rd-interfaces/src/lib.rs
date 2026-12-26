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

    methods!("rustdroid.events" version 1 {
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

pub mod display {
    use super::*;

    pub const NAME: &str = "rustdroid.display";

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub struct DisplayInfo {
        pub width: u32,
        pub height: u32,
        pub bits_per_pixel: u32,
        /// Bytes per row, which may exceed the width.
        pub stride: u32,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub struct Placement {
        pub x: u32,
        pub y: u32,
        /// Size of the buffer.
        pub width: u32,
        pub height: u32,
    }

    methods!("rustdroid.display" version 1 {
        Info = 0 (()) -> DisplayInfo;
        Fill = 1 (u32) -> ();
        // Copies the buffer sent with the call to a position on screen.
        Show = 2 (Placement) -> ();
    });
}

pub mod input {
    use super::*;

    pub const NAME: &str = "rustdroid.input";

    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    pub struct KeyEvent {
        pub sequence: u64,
        pub device: String,
        /// Linux key or button code.
        pub code: u16,
        /// 0 released, 1 pressed, 2 repeating.
        pub value: i32,
        /// Where the pointer was, if there is one.
        pub pointer: Option<(u16, u16)>,
    }

    /// The pointer position, scaled to the full `u16` range.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub struct Pointer {
        /// Increases with every movement.
        pub sequence: u64,
        pub x: u16,
        pub y: u16,
    }

    methods!("rustdroid.input" version 2 {
        // Keys and buttons after a sequence number, oldest first.
        Since = 0 (u64) -> Vec<KeyEvent>;
        // The pointer, once it has moved past a sequence number. Waits a while for that.
        AwaitPointer = 1 (u64) -> Option<Pointer>;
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
    pub const DISPLAY: u32 = 906;
    pub const INPUT: u32 = 907;
    pub const STORAGE: u32 = 908;
    pub const NETWORK: u32 = 909;
    pub const FIRST_APP: u32 = 10_000;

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
            super::display::NAME => Some(DISPLAY),
            super::input::NAME => Some(INPUT),
            super::storage::NAME => Some(STORAGE),
            super::network::NAME => Some(NETWORK),
            _ => None,
        }
    }
}
