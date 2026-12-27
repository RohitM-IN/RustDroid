//! RustDroid IPC over Unix domain sockets. Linux only; empty elsewhere.
#![cfg(target_os = "linux")]

mod changes;
mod client;
mod files;
mod peek;
mod server;

pub use changes::Changes;
pub use client::{Client, ClientError, Subscription};
pub use files::MAX_FILES;
pub use server::{AppLimits, Limits, Peer, Server};
