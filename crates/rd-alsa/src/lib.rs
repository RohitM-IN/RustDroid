//! Playback through the kernel's ALSA interface (see README.md).

#![cfg(target_os = "linux")]

mod sys;

use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::os::fd::AsFd;
use std::path::Path;

/// Frames the kernel holds at most: about 70 ms, so that a change is heard at
/// once, and still enough that a busy machine does not make it stutter.
const BUFFER: u32 = 3072;
/// Frames between the times the kernel wakes the writer, at least.
const PERIOD: u32 = 512;

/// An open playback device.
pub struct Pcm {
    file: File,
    channels: usize,
    /// Frames in a period, which is what the kernel wakes on.
    period: usize,
    /// Frames of the last period that have been written.
    filled: usize,
}

impl Pcm {
    /// Opens a playback device such as `/dev/snd/pcmC0D0p` for `channels` of signed 16-bit
    /// samples, `rate` frames a second. Fails if the device cannot do exactly that.
    pub fn open(device: impl AsRef<Path>, channels: u32, rate: u32) -> io::Result<Self> {
        let file = OpenOptions::new().write(true).open(device)?;
        let mut params = sys::HwParams::any();
        params.only(sys::ACCESS, sys::ACCESS_RW_INTERLEAVED);
        params.only(sys::FORMAT, sys::FORMAT_S16_LE);
        params.only(sys::SUBFORMAT, 0);
        params.between(sys::CHANNELS, channels, channels);
        params.between(sys::RATE, rate, rate);
        params.between(sys::PERIOD_SIZE, PERIOD, u32::MAX);
        params.between(sys::BUFFER_SIZE, PERIOD * 2, BUFFER);
        sys::set_params(file.as_fd(), &mut params)?;
        sys::prepare(file.as_fd())?;
        Ok(Self {
            file,
            channels: channels as usize,
            period: params.lowest(sys::PERIOD_SIZE).max(1) as usize,
            filled: 0,
        })
    }

    /// Plays whole frames, waiting while the device is full. After the device has run dry, it
    /// is started again.
    pub fn write(&mut self, samples: &[i16]) -> io::Result<()> {
        if !samples.len().is_multiple_of(self.channels) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let bytes: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
        let frame = self.channels * 2;
        let mut done = 0;
        let mut recovered = false;
        while done < bytes.len() {
            match self.file.write(&bytes[done..]) {
                // The kernel takes whole frames.
                Ok(written) if written >= frame => {
                    done += written;
                    recovered = false;
                }
                Ok(_) => return Err(io::ErrorKind::WriteZero.into()),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                // EPIPE: nothing came in time. Once is made good.
                Err(e) if e.kind() == io::ErrorKind::BrokenPipe && !recovered => {
                    sys::prepare(self.file.as_fd())?;
                    recovered = true;
                }
                Err(e) => return Err(e),
            }
        }
        self.filled = (self.filled + samples.len() / self.channels) % self.period;
        Ok(())
    }

    /// Frames written and not yet heard.
    pub fn delay(&self) -> u64 {
        // An error means the device is not running, so nothing is waiting.
        sys::delay(self.file.as_fd()).map_or(0, |frames| frames.max(0) as u64)
    }

    /// Waits until everything written has been heard. Nothing more can be written until
    /// [`Pcm::stop`].
    pub fn drain(&mut self) -> io::Result<()> {
        // Some cards play only whole periods, and would be waited for in vain.
        if self.filled > 0 {
            let silence = vec![0; (self.period - self.filled) * self.channels];
            self.write(&silence)?;
        }
        sys::drain(self.file.as_fd())
    }

    /// Silences the device at once, forgetting what has not been heard.
    pub fn stop(&mut self) -> io::Result<()> {
        sys::drop_frames(self.file.as_fd())?;
        self.filled = 0;
        sys::prepare(self.file.as_fd())
    }
}
