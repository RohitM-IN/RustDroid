//! The short sound of a notification, made here: two notes, dying away.

/// Samples a second, one byte each.
const RATE: u32 = 8000;
/// Its length, a whole number of fours, as the buffer it is sent in is.
const SAMPLES: u32 = 3200;

/// It as a sound file.
pub fn file() -> Vec<u8> {
    let mut file = Vec::with_capacity(44 + SAMPLES as usize);
    file.extend(b"RIFF");
    file.extend((36 + SAMPLES).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16u32.to_le_bytes());
    // Plain samples, one channel.
    file.extend([1, 0, 1, 0]);
    file.extend(RATE.to_le_bytes());
    file.extend(RATE.to_le_bytes());
    file.extend([1, 0, 8, 0]);
    file.extend(b"data");
    file.extend(SAMPLES.to_le_bytes());
    let half = SAMPLES / 2;
    file.extend((0..SAMPLES).map(|sample| {
        // Samples in half a wave: the second note is the higher.
        let wave = if sample < half { 5 } else { 4 };
        let loud = 48 * (half - sample % half) / half;
        let up = (sample / wave) % 2 == 0;
        if up {
            128 + loud as u8
        } else {
            128 - loud as u8
        }
    }));
    file
}

#[cfg(test)]
mod tests {
    #[test]
    fn it_is_a_whole_sound_file() {
        let file = super::file();
        assert_eq!(file.len() % 4, 0);
        assert_eq!(file[4..8], (file.len() as u32 - 8).to_le_bytes());
    }
}
