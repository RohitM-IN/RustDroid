//! What ringing is: a notification, and a sound made here.

use super::ALARM;
use rd_sdk::Device;

/// A second of beeping, as a sound file: 8000 samples a second, one byte each.
fn beeps() -> Vec<u8> {
    const RATE: u32 = 8000;
    let mut file = Vec::new();
    file.extend(b"RIFF");
    file.extend((36 + RATE).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16u32.to_le_bytes());
    // Plain samples, one channel.
    file.extend([1, 0, 1, 0]);
    file.extend(RATE.to_le_bytes());
    file.extend(RATE.to_le_bytes());
    file.extend([1, 0, 8, 0]);
    file.extend(b"data");
    file.extend(RATE.to_le_bytes());
    // Four beeps of 1000 Hz, each an eighth of a second, with as long between.
    file.extend((0..RATE).map(|at| match (at / 1000 % 2, at / 4 % 2) {
        (0, 0) => 192,
        (0, _) => 64,
        _ => 128,
    }));
    file
}

pub(super) fn ring(device: &mut Device) {
    // Seen on the lock screen and in the panel, should the sound be missed.
    device.notify(ALARM, "Timer", "Time is up");
    // Kept in the directory only this application can write to.
    let storage = device.storage();
    if storage.write("ring.wav", &beeps()).is_ok() {
        device.ring(std::path::Path::new("/data/ring.wav"), "Timer");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ring_is_a_whole_sound_file() {
        let file = beeps();
        assert_eq!(file.len(), 44 + 8000);
        assert_eq!(file[4..8], (file.len() as u32 - 8).to_le_bytes());
    }
}
