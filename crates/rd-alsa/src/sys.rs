//! The kernel's side, from `include/uapi/sound/asound.h`.

use std::io;
use std::os::fd::{AsRawFd, BorrowedFd};

/// Parameters that are one of a set.
pub const ACCESS: usize = 0;
pub const FORMAT: usize = 1;
pub const SUBFORMAT: usize = 2;
/// Parameters that are a number; the first is 8.
const FIRST_INTERVAL: usize = 8;
pub const CHANNELS: usize = 10;
pub const RATE: usize = 11;
pub const PERIOD_SIZE: usize = 13;
pub const BUFFER_SIZE: usize = 17;

pub const ACCESS_RW_INTERLEAVED: u32 = 3;
pub const FORMAT_S16_LE: u32 = 2;

/// `struct snd_interval`'s flag that only whole numbers are meant.
const INTEGER: u32 = 1 << 2;

/// `struct snd_pcm_hw_params`. Its masks are 256 bits, and its intervals a lowest value, a
/// highest and flags.
#[repr(C)]
pub struct HwParams {
    flags: u32,
    /// Three in use and five reserved.
    masks: [[u32; 8]; 8],
    /// Twelve in use and nine reserved.
    intervals: [[u32; 3]; 21],
    rmask: u32,
    cmask: u32,
    info: u32,
    msbits: u32,
    rate_num: u32,
    rate_den: u32,
    /// `snd_pcm_uframes_t`, the size of a pointer.
    fifo_size: usize,
    reserved: [u8; 64],
}

impl HwParams {
    /// Anything the device can do.
    pub fn any() -> Self {
        Self {
            flags: 0,
            masks: [[u32::MAX; 8]; 8],
            intervals: [[0, u32::MAX, 0]; 21],
            rmask: u32::MAX,
            cmask: 0,
            info: u32::MAX,
            msbits: 0,
            rate_num: 0,
            rate_den: 0,
            fifo_size: 0,
            reserved: [0; 64],
        }
    }

    pub fn only(&mut self, parameter: usize, value: u32) {
        let mask = &mut self.masks[parameter];
        *mask = [0; 8];
        mask[value as usize / 32] = 1 << (value % 32);
    }

    /// The lowest value of a number; once set, the one chosen.
    pub fn lowest(&self, parameter: usize) -> u32 {
        self.intervals[parameter - FIRST_INTERVAL][0]
    }

    pub fn between(&mut self, parameter: usize, lowest: u32, highest: u32) {
        self.intervals[parameter - FIRST_INTERVAL] = [lowest, highest, INTEGER];
    }
}

/// The calls, as the kernel numbers them.
#[allow(unsafe_code)]
mod calls {
    use super::HwParams;

    nix::ioctl_readwrite!(hw_params, b'A', 0x11, HwParams);
    nix::ioctl_read!(delay, b'A', 0x21, isize);
    nix::ioctl_none!(prepare, b'A', 0x40);
    nix::ioctl_none!(drop_frames, b'A', 0x43);
    nix::ioctl_none!(drain, b'A', 0x44);
}

#[allow(unsafe_code)]
pub fn set_params(device: BorrowedFd<'_>, params: &mut HwParams) -> io::Result<()> {
    // SAFETY: the descriptor is open for as long as it is borrowed. The kernel reads and writes
    // exactly one `snd_pcm_hw_params`, which `HwParams` is laid out as, through a pointer from
    // an exclusive reference, and keeps no pointer to it.
    unsafe { calls::hw_params(device.as_raw_fd(), params) }?;
    Ok(())
}

#[allow(unsafe_code)]
pub fn delay(device: BorrowedFd<'_>) -> io::Result<isize> {
    let mut frames = 0;
    // SAFETY: the descriptor is open for as long as it is borrowed. The kernel writes one
    // `snd_pcm_sframes_t`, the size of a pointer, to `frames`, which outlives the call.
    unsafe { calls::delay(device.as_raw_fd(), &mut frames) }?;
    Ok(frames)
}

#[allow(unsafe_code)]
pub fn prepare(device: BorrowedFd<'_>) -> io::Result<()> {
    // SAFETY: an open descriptor, and a call that takes no argument.
    unsafe { calls::prepare(device.as_raw_fd()) }?;
    Ok(())
}

#[allow(unsafe_code)]
pub fn drop_frames(device: BorrowedFd<'_>) -> io::Result<()> {
    // SAFETY: an open descriptor, and a call that takes no argument.
    unsafe { calls::drop_frames(device.as_raw_fd()) }?;
    Ok(())
}

#[allow(unsafe_code)]
pub fn drain(device: BorrowedFd<'_>) -> io::Result<()> {
    // SAFETY: an open descriptor, and a call that takes no argument.
    unsafe { calls::drain(device.as_raw_fd()) }?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{offset_of, size_of};

    #[test]
    fn the_structure_is_laid_out_as_the_kernels() {
        assert_eq!(offset_of!(HwParams, masks), 4);
        assert_eq!(offset_of!(HwParams, intervals), 260);
        assert_eq!(offset_of!(HwParams, rmask), 512);
        // What a C compiler says on a 64-bit machine.
        if size_of::<usize>() == 8 {
            assert_eq!(offset_of!(HwParams, fifo_size), 536);
            assert_eq!(size_of::<HwParams>(), 608);
        }
    }
}
