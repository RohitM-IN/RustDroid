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
