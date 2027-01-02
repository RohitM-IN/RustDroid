//! What the developer tool, `rdb`, and the device say to each other, over a serial port to the
//! computer: in the emulator a virtual one, which works as a cable does.
//!
//! Each message is a frame: `RDB1`, the length, and the message with its number. The port has no
//! notion of a connection, so either side may find half a frame or one meant for a program that
//! has gone. A reader skips to the next `RDB1`, and a reply carries its request's number.

use rd_interfaces::log::{Kind, Record};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

const MAGIC: &[u8; 4] = b"RDB1";
/// The most a message may take.
const FRAME: usize = 64 * 1024;
/// The most of a file one message carries.
pub const CHUNK: usize = 48 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Request {
    Info,
    Packages,
    /// Part of a package to be installed, from `offset`; nought starts it afresh.
    Upload {
        offset: u64,
        data: Vec<u8>,
    },
    /// Installs what has been uploaded.
    Install,
    Uninstall(String),
    Start(String),
    Stop(String),
    /// What the log holds of one history, newer than the record of this number.
    Logs {
        kind: Kind,
        after: u64,
    },
    /// A folder among the shared files; empty for the top.
    Files(String),
    /// Part of a shared file to be written. With `last` the file gets its name.
    Push {
        path: String,
        offset: u64,
        data: Vec<u8>,
        last: bool,
    },
    Pull {
        path: String,
        offset: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Info {
    pub name: String,
    pub version: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Package {
    pub id: String,
    pub name: String,
    pub version: u32,
    pub system: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct File {
    pub name: String,
    pub folder: bool,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Reply {
    Done,
    Info(Info),
    Packages(Vec<Package>),
    Installed(Package),
    /// Newest first, and perhaps not all there are: ask again after the newest.
    Logs(Vec<Record>),
    Files(Vec<File>),
    /// Nothing at the end of the file.
    Data(Vec<u8>),
    /// Why it was not done, in words.
    Failed(String),
}

/// A message as a frame. `None` if it is too large to be one.
pub fn frame<T: Serialize>(number: u32, message: &T) -> Option<Vec<u8>> {
    let body = postcard::to_stdvec(&(number, message)).ok()?;
    if body.len() > FRAME {
        return None;
    }
    let mut frame = MAGIC.to_vec();
    frame.extend_from_slice(&(body.len() as u32).to_le_bytes());
    frame.extend_from_slice(&body);
    Some(frame)
}

/// Puts frames together from what arrives.
#[derive(Default)]
pub struct Frames(Vec<u8>);

impl Frames {
    pub fn add(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }

    /// Whether part of a frame has arrived, and not the rest.
    pub fn waiting(&self) -> bool {
        !self.0.is_empty()
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// The next whole message, skipping anything that is not one.
    pub fn take<T: DeserializeOwned>(&mut self) -> Option<(u32, T)> {
        loop {
            let start = self.0.windows(4).position(|four| four == MAGIC);
            // Keeps what could be the start of the next one.
            let junk = start.unwrap_or_else(|| self.0.len().saturating_sub(3));
            self.0.drain(..junk);
            start?;
            let length = u32::from_le_bytes(self.0.get(4..8)?.try_into().ok()?) as usize;
            if length > FRAME {
                self.0.drain(..4);
                continue;
            }
            let body = self.0.get(8..8 + length)?;
            let message = postcard::from_bytes(body).ok();
            self.0.drain(..8 + length);
            if message.is_some() {
                return message;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_is_found_among_what_is_not_one() {
        let request = Request::Start("com.example.a".into());
        let sent = frame(7, &request).unwrap();
        let mut frames = Frames::default();
        frames.add(b"left over RD");
        // A length no frame may have.
        frames.add(b"RDB1\xff\xff\xff\xff");
        let (first, rest) = sent.split_at(5);
        frames.add(first);
        assert_eq!(frames.take::<Request>(), None);
        assert!(frames.waiting());
        frames.add(rest);
        assert_eq!(frames.take::<Request>(), Some((7, request)));
        assert!(!frames.waiting());
    }

    #[test]
    fn a_whole_chunk_fits_in_a_frame() {
        let data = vec![0xff; CHUNK];
        let push = Request::Push {
            path: "x".repeat(1024),
            offset: u64::MAX,
            data,
            last: true,
        };
        assert!(frame(u32::MAX, &push).is_some());
    }
}
