//! RustDroid IPC over Unix domain sockets. Linux only; empty elsewhere.
#![cfg(target_os = "linux")]

mod client;
mod server;

pub use client::{Client, ClientError};
pub use server::{Limits, Peer, Server};
