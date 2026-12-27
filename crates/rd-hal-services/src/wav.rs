//! WAV files: 16-bit PCM, mono or stereo. The file is hostile input.

use std::fs::File;
use std::io;
use std::os::unix::fs::FileExt;

/// Chunks looked through for the two that matter.
const CHUNKS: usize = 64;

pub struct Wav {
    file: File,
    channels: u16,
    pub rate: u32,
    /// Where the samples are.
    start: u64,
    pub frames: u64,
}

fn invalid(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why)
}

impl Wav {
    pub fn open(file: File) -> io::Result<Self> {
        // Anything else, such as a pipe, could keep the service waiting.
        let data = file.metadata()?;
        if !data.is_file() {
            return Err(invalid("not an ordinary file"));
        }
        let mut header = [0; 12];
        file.read_exact_at(&mut header, 0)?;
        if &header[..4] != b"RIFF" || &header[8..] != b"WAVE" {
            return Err(invalid("not a WAV file"));
        }
        let mut at = 12;
        let mut format = None;
        for _ in 0..CHUNKS {
            let mut chunk = [0; 8];
            file.read_exact_at(&mut chunk, at)?;
            let size = u64::from(u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]));
            at += 8;
            match &chunk[..4] {
                b"fmt " if size >= 16 => {
                    let mut fmt = [0; 16];
                    file.read_exact_at(&mut fmt, at)?;
                    let word = |i: usize| u16::from_le_bytes([fmt[i], fmt[i + 1]]);
                    let rate = u32::from_le_bytes([fmt[4], fmt[5], fmt[6], fmt[7]]);
                    let (kind, channels, bits) = (word(0), word(2), word(14));
                    // 0xFFFE is the longer header of the same thing.
                    if ![1, 0xFFFE].contains(&kind) || bits != 16 || !(1..=2).contains(&channels) {
                        return Err(invalid("only 16-bit mono or stereo PCM is played"));
                    }
                    if !(8_000..=192_000).contains(&rate) {
                        return Err(invalid("unplayable sample rate"));
                    }
                    format = Some((channels, rate));
                }
                b"data" => {
                    let (channels, rate) = format.ok_or_else(|| invalid("no format"))?;
                    // A file cut short plays as far as it goes.
                    let size = size.min(data.len().saturating_sub(at));
                    return Ok(Self {
                        file,
                        channels,
                        rate,
                        start: at,
                        frames: size / (u64::from(channels) * 2),
                    });
                }
                _ => {}
            }
            // Chunks start on even bytes.
            at += size + (size & 1);
        }
        Err(invalid("no sound in it"))
    }

    /// Up to `most` frames from frame `from`, as stereo, fading from the first volume to the
    /// second, in percent of the slider. Empty at the end.
    pub fn read(&self, from: u64, most: u64, volume: (u8, u8)) -> io::Result<Vec<i16>> {
        let frames = most.min(self.frames.saturating_sub(from));
        let size = u64::from(self.channels) * 2;
        let mut bytes = vec![0; (frames * size) as usize];
        self.file
            .read_exact_at(&mut bytes, self.start + from * size)?;
        // The ear hears ratios: squared, the slider sounds even along its length.
        let gain = |volume: u8| i64::from(volume.min(100)).pow(2);
        let (start, end) = (gain(volume.0), gain(volume.1));
        Ok(bytes
            .chunks_exact(size as usize)
            .enumerate()
            .flat_map(|(at, frame)| {
                let gain = start + (end - start) * (at as i64 + 1) / frames as i64;
                let scaled =
                    |b: &[u8]| (i64::from(i16::from_le_bytes([b[0], b[1]])) * gain / 10_000) as i16;
                let left = scaled(frame);
                let right = if self.channels == 2 {
                    scaled(&frame[2..])
                } else {
                    left
                };
                [left, right]
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn wav(name: &str, channels: u16, bits: u16, data: &[u8]) -> io::Result<Wav> {
        let mut bytes = b"RIFF\0\0\0\0WAVE".to_vec();
        // A chunk of no interest, of odd length.
        bytes.extend(b"LIST\x01\0\0\0x\0fmt \x10\0\0\0\x01\0");
        bytes.extend(channels.to_le_bytes());
        bytes.extend(8000_u32.to_le_bytes());
        bytes.extend([0; 6]);
        bytes.extend(bits.to_le_bytes());
        bytes.extend(b"data");
        bytes.extend((data.len() as u32).to_le_bytes());
        bytes.extend(data);
        let path = std::env::temp_dir().join(format!("rd-wav-{}-{name}", std::process::id()));
        fs::write(&path, bytes)?;
        let file = File::open(&path)?;
        fs::remove_file(path)?;
        Wav::open(file)
    }

    #[test]
    fn mono_is_played_on_both_sides_at_the_volume_asked_for() {
        let sound = wav("mono", 1, 16, &[0x10, 0x27, 0xF0, 0xD8]).unwrap();
        assert_eq!((sound.frames, sound.rate), (2, 8000));
        assert_eq!(
            sound.read(0, 10, (50, 50)).unwrap(),
            [2500, 2500, -2500, -2500]
        );
        assert_eq!(sound.read(1, 10, (100, 100)).unwrap(), [-10000, -10000]);
        assert!(sound.read(2, 10, (100, 100)).unwrap().is_empty());
        // A change of volume is spread over the piece.
        assert_eq!(
            sound.read(0, 2, (0, 100)).unwrap(),
            [5000, 5000, -10000, -10000]
        );
    }

    #[test]
    fn what_cannot_be_played_is_refused() {
        assert!(wav("bits", 1, 24, &[0; 3]).is_err());
        assert!(wav("channels", 6, 16, &[0; 12]).is_err());
        assert!(Wav::open(File::open("/dev/null").unwrap()).is_err());
    }
}
