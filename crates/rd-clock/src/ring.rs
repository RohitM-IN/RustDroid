//! What ringing is: a notification, and a sound made here.

use crate::store::TIMER_ID;
use rd_sdk::Device;

/// Samples a second, one byte each.
const RATE: u32 = 8000;
/// Over how many seconds a sound that begins quietly reaches its loudness.
const RISE: u32 = 30;

/// How one alarm or the timer is to sound.
#[derive(Clone, Copy)]
pub(super) struct Sound {
    /// By its place in [`crate::alarms::TONES`].
    pub(super) tone: usize,
    pub(super) seconds: u32,
    /// Percent.
    pub(super) volume: u32,
    /// Begins quietly.
    pub(super) gradual: bool,
}

/// The sound as a sound file: the same second again and again.
fn file(sound: Sound) -> Vec<u8> {
    let samples = RATE * sound.seconds;
    let mut file = Vec::with_capacity(44 + samples as usize);
    file.extend(b"RIFF");
    file.extend((36 + samples).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16u32.to_le_bytes());
    // Plain samples, one channel.
    file.extend([1, 0, 1, 0]);
    file.extend(RATE.to_le_bytes());
    file.extend(RATE.to_le_bytes());
    file.extend([1, 0, 8, 0]);
    file.extend(b"data");
    file.extend(samples.to_le_bytes());
    // Half a wave is this far from silence, which is 128: all the way at full volume.
    let full = 127 * sound.volume.min(100) / 100;
    file.extend((0..samples).map(|sample| {
        let at = sample % RATE;
        // Whether it is on, and how many samples half a wave takes.
        let (on, half) = match sound.tone {
            // Four beeps, each an eighth of a second, with as long between.
            0 => (at / 1000 % 2 == 0, 4),
            // Two notes, high then low.
            1 => (at < 7000, if at < 3500 { 5 } else { 7 }),
            // Slow beats.
            _ => (at % 4000 < 2000, 9),
        };
        // From a tenth, a step each second.
        let loud = if sound.gradual {
            full * (sample / RATE + 1).clamp(RISE / 10, RISE) / RISE
        } else {
            full
        };
        match (on, at / half % 2) {
            (false, _) => 128,
            (true, 0) => 128 + loud as u8,
            (true, _) => 128 - loud as u8,
        }
    }));
    file
}

/// Rings for the timer or for an alarm, whose number with the system is `id`.
pub(super) fn ring(device: &mut Device, id: u32, title: &str, text: &str, sound: Sound) {
    // Seen on the lock screen and in the panel, should the sound be missed.
    if id == TIMER_ID {
        device.notify_with(id, title, text, &["Restart"]);
    } else {
        device.notify(id, title, text);
    }
    // Kept in the directory only this application can write to.
    let storage = device.storage();
    if storage.write("ring.wav", &file(sound)).is_ok() {
        device.ring(std::path::Path::new("/data/ring.wav"), title);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_sound_is_a_whole_sound_file_as_long_and_loud_as_asked() {
        let mut sound = Sound {
            tone: 0,
            seconds: 60,
            volume: 50,
            gradual: false,
        };
        for tone in 0..3 {
            sound.tone = tone;
            let file = file(sound);
            assert_eq!(file.len(), 44 + 60 * 8000);
            assert_eq!(file[4..8], (file.len() as u32 - 8).to_le_bytes());
            assert_eq!(file[44], 128 + 63);
        }
        sound.gradual = true;
        let file = file(sound);
        assert!(file[44] < 128 + 63);
        assert_eq!(file[44 + 59 * 8000], file[44 + 40 * 8000]);
    }
}
