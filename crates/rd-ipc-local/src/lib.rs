//! RustDroid IPC over Unix domain sockets. Linux only; empty elsewhere.
#![cfg(target_os = "linux")]

mod client;
mod files;
mod server;

pub use client::{Client, ClientError};
pub use files::MAX_FILES;
pub use server::{AppLimits, Limits, Peer, Server};
