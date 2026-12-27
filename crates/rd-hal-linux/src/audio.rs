//! Sound, through ALSA.

use rd_alsa::Pcm;
use rd_hal::{AudioHal, AudioOut};
use std::io;

/// The first playback device of the first card.
pub const DEVICE: &str = "/dev/snd/pcmC0D0p";

pub struct AlsaAudio;

struct Output(Pcm);

impl AudioHal for AlsaAudio {
    fn open(&self, channels: u32, rate: u32) -> io::Result<Box<dyn AudioOut>> {
        Ok(Box::new(Output(Pcm::open(DEVICE, channels, rate)?)))
    }
}

impl AudioOut for Output {
    fn write(&mut self, samples: &[i16]) -> io::Result<()> {
        self.0.write(samples)
    }

    fn delay(&self) -> u64 {
        self.0.delay()
    }

    fn drain(&mut self) -> io::Result<()> {
        self.0.drain()
    }

    fn stop(&mut self) -> io::Result<()> {
        self.0.stop()
    }
}
