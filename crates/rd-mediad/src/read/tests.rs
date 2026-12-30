use super::*;
use std::fs;

fn file(name: &str, bytes: &[u8]) -> File {
    let path = std::env::temp_dir().join(format!("rd-mediad-{}-{name}", std::process::id()));
    fs::write(&path, bytes).unwrap();
    let file = File::open(&path).unwrap();
    let _ = fs::remove_file(path);
    file
}

fn png(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, width, height);
    encoder.set_color(png::ColorType::Grayscale);
    let mut writer = encoder.write_header().unwrap();
    writer
        .write_image_data(&vec![9; (width * height) as usize])
        .unwrap();
    writer.finish().unwrap();
    bytes
}

/// Two seconds of silence in a WAV file, eight thousand frames a second.
fn wav() -> Vec<u8> {
    let mut bytes = b"RIFF".to_vec();
    bytes.extend(32036_u32.to_le_bytes());
    bytes.extend(b"WAVEfmt ");
    // Its length, then plain samples of one channel.
    bytes.extend(16_u32.to_le_bytes());
    bytes.extend([1, 0, 1, 0]);
    bytes.extend(8000_u32.to_le_bytes());
    bytes.extend(16000_u32.to_le_bytes());
    bytes.extend([2, 0, 16, 0]);
    bytes.extend(b"data");
    bytes.extend(32000_u32.to_le_bytes());
    bytes.resize(bytes.len() + 32000, 0);
    bytes
}

/// A frame of an ID3v2.3 tag: its name, length, flags and body.
fn frame(name: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut frame = name.to_vec();
    frame.extend((body.len() as u32).to_be_bytes());
    frame.extend([0, 0]);
    frame.extend(body);
    frame
}

/// A short MP3 of silence with a title, an artist and cover art.
fn mp3(cover: &[u8]) -> Vec<u8> {
    // Each text begins with the byte that says it is Latin-1.
    let mut tags = frame(b"TIT2", b"\0Rain");
    tags.extend(frame(b"TPE1", b"\0Someone"));
    let mut picture = b"\0image/png\0\x03\0".to_vec();
    picture.extend(cover);
    tags.extend(frame(b"APIC", &picture));

    let mut bytes = b"ID3\x03\0\0".to_vec();
    // The tag's length, seven bits to a byte.
    let length = tags.len() as u32;
    bytes.extend([21, 14, 7, 0].map(|shift| (length >> shift) as u8 & 0x7f));
    bytes.extend(tags);
    // MPEG-1 layer III frames, 128 kbit/s at 44100 Hz: 417 bytes each.
    for _ in 0..20 {
        bytes.extend([0xff, 0xfb, 0x90, 0x00]);
        bytes.resize(bytes.len() + 413, 0);
    }
    bytes
}

#[test]
fn a_picture_is_measured_and_given_a_thumbnail() {
    let read = details(file("a.png", &png(600, 300)), Kind::Picture);
    let expected = Details::Picture {
        width: 600,
        height: 300,
    };
    assert_eq!(read.details, expected);
    let small = thumbnail(file("b.png", &png(600, 300)), Kind::Picture).unwrap();
    assert_eq!(Picture::measure(&small.encode()), Some((256, 128)));
}

#[test]
fn a_sound_is_read_for_its_length() {
    let read = details(file("a.wav", &wav()), Kind::Sound);
    let expected = Details::Sound {
        artist: String::new(),
        album: String::new(),
        duration_ms: 2000,
    };
    assert_eq!(read.details, expected);
    assert!(thumbnail(file("b.wav", &wav()), Kind::Sound).is_none());
}

#[test]
fn a_sound_is_read_for_its_tags_and_cover_art() {
    let song = mp3(&png(300, 300));
    let read = details(file("a.mp3", &song), Kind::Sound);
    assert_eq!(read.title.as_deref(), Some("Rain"));
    let Details::Sound {
        artist,
        duration_ms,
        ..
    } = read.details
    else {
        panic!("{:?}", read.details);
    };
    assert_eq!(artist, "Someone");
    assert!((400..700).contains(&duration_ms), "{duration_ms}");
    let small = thumbnail(file("b.mp3", &song), Kind::Sound).unwrap();
    assert_eq!(Picture::measure(&small.encode()), Some((256, 256)));
}

#[test]
fn what_cannot_be_read_is_marked_so() {
    for kind in [Kind::Picture, Kind::Sound] {
        assert_eq!(details(file("junk", b"junk"), kind), Read::FAILED);
        assert!(thumbnail(file("junk2", b"junk"), kind).is_none());
    }
}
