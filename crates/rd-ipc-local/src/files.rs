//! Open files travelling with frames, as `SCM_RIGHTS` messages.

use rustix::io::Errno;
use rustix::net::{
    RecvAncillaryBuffer, RecvAncillaryMessage, RecvFlags, ReturnFlags, SendAncillaryBuffer,
    SendAncillaryMessage, SendFlags, recvmsg, sendmsg,
};
use std::io::{self, IoSlice, IoSliceMut, Read, Write};
use std::mem::MaybeUninit;
use std::os::fd::{BorrowedFd, OwnedFd};
use std::os::unix::net::UnixStream;

/// The most files one request may carry.
pub const MAX_FILES: usize = 4;

/// Writes to a stream, attaching the files to the first bytes written.
pub(crate) struct Sender<'a> {
    pub stream: &'a UnixStream,
    pub files: &'a [BorrowedFd<'a>],
}

impl Write for Sender<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.files.is_empty() {
            return self.stream.write(bytes);
        }
        let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(MAX_FILES))];
        let mut control = SendAncillaryBuffer::new(&mut space);
        if !control.push(SendAncillaryMessage::ScmRights(self.files)) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "too many files",
            ));
        }
        let sent = sendmsg(
            self.stream,
            &[IoSlice::new(bytes)],
            &mut control,
            SendFlags::NOSIGNAL,
        )?;
        self.files = &[];
        Ok(sent)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.stream.flush()
    }
}

/// Reads from a stream, keeping the files that arrive. A peer that sends more than
/// [`MAX_FILES`] before they are taken is an error.
pub(crate) struct Receiver<'a> {
    pub stream: &'a UnixStream,
    pub files: Vec<OwnedFd>,
}

impl Read for Receiver<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(MAX_FILES))];
        let mut control = RecvAncillaryBuffer::new(&mut space);
        let received = recvmsg(
            self.stream,
            &mut [IoSliceMut::new(buffer)],
            &mut control,
            RecvFlags::CMSG_CLOEXEC,
        )
        .map_err(|e: Errno| io::Error::from(e))?;
        for message in control.drain() {
            if let RecvAncillaryMessage::ScmRights(files) = message {
                self.files.extend(files);
            }
        }
        // Truncation means files were discarded, so the request cannot be trusted.
        if received.flags.contains(ReturnFlags::CTRUNC) || self.files.len() > MAX_FILES {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "too many files"));
        }
        Ok(received.bytes)
    }
}
