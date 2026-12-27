//! Looking at a socket without waiting, and without the calls a sandboxed application is
//! not allowed.

use nix::errno::Errno;
use nix::sys::socket::{MsgFlags, recv};
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixStream;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Waiting {
    Nothing,
    Data,
    Closed,
}

pub(crate) fn peek(stream: &UnixStream) -> Waiting {
    let flags = MsgFlags::MSG_PEEK | MsgFlags::MSG_DONTWAIT;
    match recv(stream.as_raw_fd(), &mut [0; 1], flags) {
        Ok(0) => Waiting::Closed,
        Ok(_) => Waiting::Data,
        Err(Errno::EAGAIN | Errno::EINTR) => Waiting::Nothing,
        Err(_) => Waiting::Closed,
    }
}
