//! Reading a file for its details and thumbnail. The files came from anywhere, so what is taken
//! from them is limited.

use crate::library::Read;
use rd_interfaces::media::{Details, Kind, THUMBNAIL};
use rd_picture::Picture;
use std::fs::File;
use std::io::Read as _;
use symphonia::core::common::Limit;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::{MetadataOptions, StandardTag};

/// A picture file larger than this is not read.
const MOST_PICTURE: u64 = 32 << 20;
/// Cover art larger than this is left alone.
const MOST_COVER: usize = 4 << 20;
/// A title, artist or album is cut to this many characters.
const MOST_TEXT: usize = 200;

pub fn details(file: File, kind: Kind) -> Read {
    let read = match kind {
        Kind::Picture => picture(file),
        Kind::Sound => sound(file).map(|sound| sound.read),
    };
    read.unwrap_or(Read::FAILED)
}

/// The picture itself or the sound's cover art, made small. `None` if there is neither.
pub fn thumbnail(file: File, kind: Kind) -> Option<Picture> {
    let bytes = match kind {
        Kind::Picture => bytes_of(file)?,
        Kind::Sound => sound(file)?.cover?,
    };
    Some(Picture::decode(&bytes)?.shrunk(THUMBNAIL))
}

fn bytes_of(file: File) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    file.take(MOST_PICTURE + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= MOST_PICTURE).then_some(bytes)
}

fn picture(file: File) -> Option<Read> {
    let (width, height) = Picture::measure(&bytes_of(file)?)?;
    Some(Read {
        title: None,
        details: Details::Picture { width, height },
    })
}

struct Sound {
    read: Read,
    cover: Option<Vec<u8>>,
}

/// What a text in a file may be shown as: one line, without what takes no room.
fn clean(text: &str) -> String {
    let hidden = |c: char| c.is_control() || matches!(c, '\u{200b}'..='\u{200f}' | '\u{feff}');
    let kept: String = text
        .chars()
        .filter(|&c| !hidden(c))
        .take(MOST_TEXT)
        .collect();
    kept.trim().to_owned()
}

fn sound(file: File) -> Option<Sound> {
    let stream = MediaSourceStream::new(Box::new(file), Default::default());
    let metadata = MetadataOptions::default().limit_visual_bytes(Limit::Maximum(MOST_COVER));
    // The contents say what it is: names are often wrong.
    let mut reader = symphonia::default::get_probe()
        .probe(&Hint::new(), stream, FormatOptions::default(), metadata)
        .ok()?;
    let (mut title, mut artist, mut album, mut cover) = (None, None, None, None);
    let mut revisions = reader.metadata();
    loop {
        if let Some(revision) = revisions.current() {
            for tag in &revision.media.tags {
                let (slot, text) = match &tag.std {
                    Some(StandardTag::TrackTitle(text)) => (&mut title, text),
                    Some(StandardTag::Artist(text)) => (&mut artist, text),
                    Some(StandardTag::Album(text)) => (&mut album, text),
                    _ => continue,
                };
                let text = clean(text);
                if !text.is_empty() {
                    slot.get_or_insert(text);
                }
            }
            if cover.is_none() {
                cover = revision.media.visuals.first().map(|v| v.data.to_vec());
            }
        }
        if revisions.pop().is_none() {
            break;
        }
    }
    let duration_ms = duration(reader.as_mut())?;
    Some(Sound {
        read: Read {
            title,
            details: Details::Sound {
                artist: artist.unwrap_or_default(),
                album: album.unwrap_or_default(),
                duration_ms,
            },
        },
        cover,
    })
}

/// How long the sound lasts: as the file says, or else by going through it without decoding.
/// `None` for a file without sound.
fn duration(reader: &mut dyn FormatReader) -> Option<u64> {
    let track = reader.default_track(TrackType::Audio)?;
    let (id, base, frames) = (track.id, track.time_base, track.num_frames);
    let Some(base) = base else {
        return Some(0);
    };
    let ticks = frames.unwrap_or_else(|| {
        let mut ticks = 0_u64;
        while let Ok(Some(packet)) = reader.next_packet() {
            if packet.track_id == id {
                ticks = ticks.saturating_add(packet.dur.get());
            }
        }
        ticks
    });
    let ms = u128::from(ticks) * 1000 * u128::from(base.numer.get()) / u128::from(base.denom.get());
    Some(u64::try_from(ms).unwrap_or(0))
}

#[cfg(test)]
mod tests;
