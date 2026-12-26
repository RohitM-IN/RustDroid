//! Pixel buffers one process draws and another reads, held in memory files.
//!
//! They are read and written, never mapped: that needs no `unsafe`, and a peer that shrinks
//! its file causes a read error instead of a fault.
#![cfg(target_os = "linux")]

use rustix::fs::{MemfdFlags, fcntl_get_seals, memfd_create};
use std::fs::File;
use std::io;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::os::unix::fs::FileExt;

/// Longest side of a buffer, which bounds what a reader allocates.
pub const MAX_SIDE: u32 = 4096;

/// XRGB8888 pixels, little-endian, in rows without padding.
pub struct Buffer {
    file: File,
    width: u32,
    height: u32,
}

fn length(width: u32, height: u32) -> io::Result<usize> {
    let valid = 1..=MAX_SIDE;
    if valid.contains(&width) && valid.contains(&height) {
        Ok(width as usize * height as usize * 4)
    } else {
        Err(io::Error::new(io::ErrorKind::InvalidInput, "buffer size"))
    }
}

impl Buffer {
    /// Creates a black buffer.
    pub fn new(width: u32, height: u32) -> io::Result<Self> {
        let length = length(width, height)?;
        let file = File::from(memfd_create("rd-buffer", MemfdFlags::CLOEXEC)?);
        file.set_len(length as u64)?;
        Ok(Self {
            file,
            width,
            height,
        })
    }

    /// Accepts a buffer of a stated size from another process.
    pub fn from_fd(file: OwnedFd, width: u32, height: u32) -> io::Result<Self> {
        let length = length(width, height)?;
        // Only memory files support seals. Reading anything else could block forever.
        fcntl_get_seals(&file)?;
        let file = File::from(file);
        if file.metadata()?.len() < length as u64 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "buffer is too small",
            ));
        }
        Ok(Self {
            file,
            width,
            height,
        })
    }

    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Replaces the whole contents.
    pub fn write(&self, pixels: &[u8]) -> io::Result<()> {
        if pixels.len() != length(self.width, self.height)? {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "wrong pixel count",
            ));
        }
        self.file.write_all_at(pixels, 0)
    }

    pub fn read(&self) -> io::Result<Vec<u8>> {
        let mut pixels = vec![0; length(self.width, self.height)?];
        self.file.read_exact_at(&mut pixels, 0)?;
        Ok(pixels)
    }
}

impl AsFd for Buffer {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.file.as_fd()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contents_round_trip_and_bad_buffers_are_rejected() {
        let buffer = Buffer::new(2, 1).unwrap();
        buffer.write(&[7; 8]).unwrap();
        assert!(buffer.write(&[7; 4]).is_err());

        let share = || buffer.as_fd().try_clone_to_owned().unwrap();
        let other = Buffer::from_fd(share(), 2, 1).unwrap();
        assert_eq!(other.read().unwrap(), [7; 8]);
        assert!(Buffer::from_fd(share(), 3, 1).is_err());
        assert!(Buffer::new(0, 1).is_err());
        assert!(Buffer::new(MAX_SIDE + 1, 1).is_err());

        let ordinary = File::open("/proc/self/exe").unwrap();
        assert!(Buffer::from_fd(ordinary.into(), 1, 1).is_err());
    }

    #[test]
    fn shrinking_the_file_is_an_error_not_a_fault() {
        let buffer = Buffer::new(2, 1).unwrap();
        let reader = Buffer::from_fd(buffer.as_fd().try_clone_to_owned().unwrap(), 2, 1).unwrap();
        buffer.file.set_len(0).unwrap();
        assert!(reader.read().is_err());
    }
}
