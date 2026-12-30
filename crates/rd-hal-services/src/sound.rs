//! Sound files: decoded into stereo frames at a rate the device takes. The file is hostile input.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::os::unix::fs::FileExt;
use std::sync::Arc;
use symphonia::core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia::core::codecs::registry::CodecRegistry;
use symphonia::core::common::Tier;
use symphonia::core::errors::Error;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo, TrackType};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::units::{TimeBase, Timestamp};
use symphonia_opus::OpusDecoder;

/// Files at a higher rate are brought down to this or just below, by whole steps.
const HIGHEST: u32 = 48_000;
/// Packets in a row that may fail to decode before the file is given up.
const BAD: usize = 64;

/// A file read at its own place, so that it can be opened afresh.
struct At {
    file: Arc<File>,
    at: u64,
    size: u64,
}

impl Read for At {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        let read = self.file.read_at(into, self.at)?;
        self.at += read as u64;
        Ok(read)
    }
}

impl Seek for At {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let at = match to {
            SeekFrom::Start(at) => Some(at),
            SeekFrom::Current(by) => self.at.checked_add_signed(by),
            SeekFrom::End(by) => self.size.checked_add_signed(by),
        };
        self.at = at.ok_or(io::ErrorKind::InvalidInput)?;
        Ok(self.at)
    }
}

impl MediaSource for At {
    fn is_seekable(&self) -> bool {
        true
    }

    fn byte_len(&self) -> Option<u64> {
        Some(self.size)
    }
}

struct Source {
    reader: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track: u32,
    base: Option<TimeBase>,
    /// Frames the container says there are, at the file's own rate.
    length: Option<u64>,
}

fn invalid(why: impl ToString) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why.to_string())
}

impl Source {
    fn open(file: &Arc<File>, size: u64) -> io::Result<Self> {
        let source = At {
            file: Arc::clone(file),
            at: 0,
            size,
        };
        let stream = MediaSourceStream::new(Box::new(source), Default::default());
        // The contents say what it is: names are often wrong.
        let reader = symphonia::default::get_probe()
            .probe(
                &Hint::new(),
                stream,
                FormatOptions::default(),
                MetadataOptions::default(),
            )
            .map_err(|_| invalid("not a sound file that is known"))?;
        let track = reader
            .default_track(TrackType::Audio)
            .ok_or_else(|| invalid("no sound in it"))?;
        let parameters = track
            .codec_params
            .as_ref()
            .and_then(|p| p.audio())
            .ok_or_else(|| invalid("no sound in it"))?;
        let mut codecs = CodecRegistry::new();
        symphonia::default::register_enabled_codecs(&mut codecs);
        codecs.register_audio_decoder_at_tier::<OpusDecoder>(Tier::Fallback);
        let decoder = codecs
            .make_audio_decoder(parameters, &AudioDecoderOptions::default())
            .map_err(|_| invalid("a kind of sound that cannot be decoded"))?;
        let (track, base, length) = (track.id, track.time_base, track.num_frames);
        Ok(Self {
            reader,
            decoder,
            track,
            base,
            length,
        })
    }

    /// The next decoded piece: its time, rate, channels and samples. `None` at the end.
    fn next(&mut self, samples: &mut Vec<i16>) -> io::Result<Option<(Timestamp, u32, usize)>> {
        let mut bad = 0;
        loop {
            let packet = match self.reader.next_packet() {
                Ok(Some(packet)) => packet,
                // A file cut short or damaged plays as far as it goes, and so does one that
                // changes kind. The MP4 reader also ends an undamaged file this way.
                Ok(None) | Err(Error::ResetRequired | Error::DecodeError(_)) => return Ok(None),
                Err(Error::IoError(e)) if e.kind() == io::ErrorKind::UnexpectedEof => {
                    return Ok(None);
                }
                Err(e) => return Err(invalid(e)),
            };
            if packet.track_id != self.track {
                continue;
            }
            match self.decoder.decode(&packet) {
                Ok(decoded) if decoded.frames() > 0 => {
                    let (rate, channels) =
                        (decoded.spec().rate(), decoded.spec().channels().count());
                    decoded.copy_to_vec_interleaved(samples);
                    return Ok(Some((packet.pts, rate, channels)));
                }
                Ok(_) => {}
                Err(Error::DecodeError(why)) => {
                    bad += 1;
                    if bad > BAD {
                        return Err(invalid(why));
                    }
                }
                Err(e) => return Err(invalid(e)),
            }
        }
    }

    /// The time of a frame counted at `rate`, and the other way about.
    fn time(&self, frame: u64, rate: u32) -> Timestamp {
        let ts = self.base.map_or(u128::from(frame), |base| {
            u128::from(frame) * u128::from(base.denom.get())
                / (u128::from(base.numer.get()) * u128::from(rate))
        });
        Timestamp::new(i64::try_from(ts).unwrap_or(i64::MAX))
    }

    fn frame(&self, time: Timestamp, rate: u32) -> u64 {
        let ts = u128::try_from(time.get()).unwrap_or(0);
        let frame = self.base.map_or(ts, |base| {
            ts * u128::from(base.numer.get()) * u128::from(rate) / u128::from(base.denom.get())
        });
        u64::try_from(frame).unwrap_or(u64::MAX)
    }
}

pub struct Sound {
    file: Arc<File>,
    size: u64,
    source: Source,
    source_rate: u32,
    /// Frames of the file that make one frame played.
    step: u32,
    /// The rate played at.
    pub rate: u32,
    /// How long it is, in frames played: exact once the end has been reached.
    pub frames: u64,
    /// Decoded stereo frames, the first of them frame `start`.
    pcm: Vec<i16>,
    start: u64,
    /// Where `pcm` starts is not known until something has been decoded after a move.
    placed: bool,
    ended: bool,
    /// What has been added up towards the next frame played.
    sum: (i64, i64, u32),
    scratch: Vec<i16>,
}

impl Sound {
    pub fn open(file: File) -> io::Result<Self> {
        // Anything else, such as a pipe, could keep the service waiting.
        let data = file.metadata()?;
        if !data.is_file() {
            return Err(invalid("not an ordinary file"));
        }
        let (file, size) = (Arc::new(file), data.len());
        let mut source = Source::open(&file, size)?;
        let mut scratch = Vec::new();
        let (_, source_rate, _) = source
            .next(&mut scratch)?
            .ok_or_else(|| invalid("no sound in it"))?;
        if !(4_000..=768_000).contains(&source_rate) {
            return Err(invalid("unplayable sample rate"));
        }
        let step = source_rate.div_ceil(HIGHEST);
        let length = match source.length {
            Some(length) => source.frame(Timestamp::new(length as i64), source_rate),
            // Raw streams do not say: they are walked through, without decoding.
            None => {
                let mut end = 0;
                while let Ok(Some(packet)) = source.reader.next_packet() {
                    if packet.track_id == source.track {
                        end = packet.pts.get().max(0) as u64 + packet.dur.get();
                    }
                }
                source.frame(Timestamp::new(end as i64), source_rate)
            }
        };
        let mut sound = Self {
            source: Source::open(&file, size)?,
            file,
            size,
            source_rate,
            step,
            rate: source_rate / step,
            frames: length / u64::from(step),
            pcm: Vec::new(),
            start: 0,
            placed: true,
            ended: false,
            sum: (0, 0, 0),
            scratch,
        };
        sound.decode()?;
        Ok(sound)
    }

    fn end(&self) -> u64 {
        self.start + self.pcm.len() as u64 / 2
    }

    /// Decodes a piece more.
    fn decode(&mut self) -> io::Result<()> {
        let Some((time, rate, channels)) = self.source.next(&mut self.scratch)? else {
            self.ended = true;
            return Ok(());
        };
        if rate != self.source_rate || channels == 0 {
            return Err(invalid("the sound changes its rate part way"));
        }
        if !self.placed {
            self.start = self.source.frame(time, rate) / u64::from(self.step);
            self.placed = true;
        }
        for frame in self.scratch.chunks_exact(channels) {
            let sample = |at: usize| i64::from(frame[at]);
            let (left, right) = match channels {
                1 => (sample(0), sample(0)),
                2 => (sample(0), sample(1)),
                // The third is the middle one, which carries the voice.
                _ => (
                    (sample(0) * 10 + sample(2) * 7) / 17,
                    (sample(1) * 10 + sample(2) * 7) / 17,
                ),
            };
            let (l, r, n) = self.sum;
            self.sum = (l + left, r + right, n + 1);
            if n + 1 == self.step {
                let over = i64::from(self.step);
                self.pcm.push(((l + left) / over) as i16);
                self.pcm.push(((r + right) / over) as i16);
                self.sum = (0, 0, 0);
            }
        }
        Ok(())
    }

    fn move_to(&mut self, frame: u64) -> io::Result<()> {
        // Somewhat before: some kinds need a run at it to decode cleanly.
        let from = frame.saturating_sub(u64::from(self.rate) / 5) * u64::from(self.step);
        let to = SeekTo::Timestamp {
            ts: self.source.time(from, self.source_rate),
            track_id: self.source.track,
        };
        // Not every reader can be taken back once it has reached the end.
        if self.ended {
            self.source = Source::open(&self.file, self.size)?;
        }
        self.pcm.clear();
        self.sum = (0, 0, 0);
        self.ended = false;
        if self.source.reader.seek(SeekMode::Accurate, to).is_ok() {
            self.source.decoder.reset();
            self.placed = false;
        } else {
            // Read through from the beginning instead.
            self.source = Source::open(&self.file, self.size)?;
            self.start = 0;
            self.placed = true;
        }
        Ok(())
    }

    /// Up to `most` frames from frame `from`, fading from the first volume to the second, in
    /// percent of the slider. Empty at the end.
    pub fn read(&mut self, from: u64, most: u64, volume: (u8, u8)) -> io::Result<Vec<i16>> {
        let second = u64::from(self.rate);
        if from < self.start || from > self.end() + 2 * second {
            self.move_to(from)?;
        }
        while !self.ended && (!self.placed || self.end() < from + most) {
            self.decode()?;
            // A second is kept behind, to go back to when paused.
            let old = from.saturating_sub(second).saturating_sub(self.start);
            if self.placed && old > second {
                let old = old.min(self.pcm.len() as u64 / 2);
                self.pcm.drain(..old as usize * 2);
                self.start += old;
            }
        }
        // Where a move went past what was asked for, it plays from where it got to.
        let skip = from.saturating_sub(self.start) * 2;
        let skip = (skip as usize).min(self.pcm.len());
        let frames = (most as usize).min((self.pcm.len() - skip) / 2);
        if self.ended && skip + frames * 2 == self.pcm.len() && frames > 0 {
            self.frames = self.end();
        } else {
            self.frames = self.frames.max(from + frames as u64);
        }
        // The ear hears ratios: squared, the slider sounds even along its length.
        let gain = |volume: u8| i64::from(volume.min(100)).pow(2);
        let (start, end) = (gain(volume.0), gain(volume.1));
        Ok(self.pcm[skip..skip + frames * 2]
            .as_chunks::<2>()
            .0
            .iter()
            .enumerate()
            .flat_map(|(at, frame)| {
                let gain = start + (end - start) * (at as i64 + 1) / frames as i64;
                let scaled = |sample: i16| (i64::from(sample) * gain / 10_000) as i16;
                [scaled(frame[0]), scaled(frame[1])]
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn wav(name: &str, channels: u16, rate: u32, samples: &[i16]) -> io::Result<Sound> {
        let data = (samples.len() * 2) as u32;
        let mut bytes = b"RIFF".to_vec();
        bytes.extend((36 + data).to_le_bytes());
        bytes.extend(b"WAVEfmt \x10\0\0\0\x01\0");
        bytes.extend(channels.to_le_bytes());
        bytes.extend(rate.to_le_bytes());
        bytes.extend((rate * u32::from(channels) * 2).to_le_bytes());
        bytes.extend((channels * 2).to_le_bytes());
        bytes.extend(16_u16.to_le_bytes());
        bytes.extend(b"data");
        bytes.extend(data.to_le_bytes());
        bytes.extend(samples.iter().flat_map(|s| s.to_le_bytes()));
        let path = std::env::temp_dir().join(format!("rd-sound-{}-{name}", std::process::id()));
        fs::write(&path, bytes)?;
        let file = File::open(&path)?;
        fs::remove_file(path)?;
        Sound::open(file)
    }

    #[test]
    fn mono_is_played_on_both_sides_at_the_volume_asked_for() {
        let mut sound = wav("mono", 1, 8000, &[10_000, -10_000]).unwrap();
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
    fn a_high_rate_is_brought_down_and_any_place_can_be_gone_to() {
        let samples: Vec<i16> = (0..384_000 * 4)
            .map(|i| (i / 384_000 * 1000) as i16)
            .collect();
        let mut sound = wav("high", 1, 384_000, &samples).unwrap();
        assert_eq!((sound.rate, sound.frames), (48_000, 48_000 * 4));
        for (from, level) in [(48_000 * 3 + 10, 3000), (48_010, 1000), (96_010, 2000)] {
            assert_eq!(sound.read(from, 2, (100, 100)).unwrap(), [level; 4]);
        }
    }

    #[test]
    fn what_cannot_be_played_is_refused() {
        assert!(wav("empty", 1, 8000, &[]).is_err());
        assert!(Sound::open(File::open("/dev/null").unwrap()).is_err());
    }

    /// Set `RD_SOUND_CORPUS` to a directory of three second files of a steady tone, of any
    /// kind, to check that each of them plays.
    #[test]
    fn every_file_of_the_corpus_plays() {
        let Ok(directory) = std::env::var("RD_SOUND_CORPUS") else {
            return;
        };
        let mut failed = Vec::new();
        for entry in fs::read_dir(directory).unwrap().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let check = || -> io::Result<()> {
                let mut sound = Sound::open(File::open(entry.path())?)?;
                let second = u64::from(sound.rate);
                let said = sound.frames;
                let mut heard = 0;
                let mut loud = 0;
                loop {
                    let piece = sound.read(heard, 512, (100, 100))?;
                    if piece.is_empty() {
                        break;
                    }
                    heard += piece.len() as u64 / 2;
                    loud = piece.iter().fold(loud, |l, s| l.max(s.unsigned_abs()));
                }
                let near = |frames: u64| frames.abs_diff(3 * second) < second / 4;
                if !near(heard) || !near(said) || loud < 2000 {
                    return Err(invalid(format!(
                        "{heard} frames heard, {said} said, at {second} a second; peak {loud}"
                    )));
                }
                // Forward after the end, and back.
                for from in [2 * second, second / 2] {
                    if sound.read(from, 512, (100, 100))?.len() != 1024 {
                        return Err(invalid("cannot go back to a place"));
                    }
                }
                Ok(())
            };
            match check() {
                Ok(()) => println!("plays: {name}"),
                Err(e) => failed.push(format!("{name}: {e}")),
            }
        }
        assert!(failed.is_empty(), "{failed:#?}");
    }
}
