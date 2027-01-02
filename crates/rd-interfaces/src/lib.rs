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

pub mod apps;
pub mod audio;
pub mod boot;
pub mod config;
pub mod device;
pub mod downloads;
pub mod events;
pub mod hello;
pub mod ids;
pub mod index;
pub mod init;
pub mod lock;
pub mod log;
pub mod manager;
pub mod media;
pub mod network;
pub mod notifications;
pub mod packages;
pub mod permissions;
pub mod picker;
pub mod power;
pub mod sensors;
pub mod storage;
pub mod time;
pub mod window;
