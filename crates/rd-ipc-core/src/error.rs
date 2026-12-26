//! What can go wrong reading a message or making a call.

use std::{error, fmt, io};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecodeError {
    Malformed(postcard::Error),
    TrailingBytes,
}

impl From<postcard::Error> for DecodeError {
    fn from(error: postcard::Error) -> Self {
        Self::Malformed(error)
    }
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Malformed(error) => write!(f, "malformed data: {error}"),
            Self::TrailingBytes => f.write_str("unexpected bytes after the value"),
        }
    }
}

impl error::Error for DecodeError {}

/// Why a frame could not be read or written. After any of these the stream
/// position is unreliable, so the connection should be closed.
#[derive(Debug)]
pub enum FrameError {
    Io(io::Error),
    /// The peer speaks a different protocol version.
    Version(u16),
    /// The payload exceeds [`MAX_PAYLOAD_LEN`](crate::MAX_PAYLOAD_LEN).
    TooLarge(usize),
    Decode(DecodeError),
}

impl From<io::Error> for FrameError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<DecodeError> for FrameError {
    fn from(error: DecodeError) -> Self {
        Self::Decode(error)
    }
}

impl fmt::Display for FrameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "I/O error: {error}"),
            Self::Version(version) => write!(f, "unsupported protocol version {version}"),
            Self::TooLarge(len) => write!(f, "payload of {len} bytes is too large"),
            Self::Decode(error) => error.fmt(f),
        }
    }
}

impl error::Error for FrameError {}
