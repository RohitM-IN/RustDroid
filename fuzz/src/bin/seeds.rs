//! Writes a few good files of each kind into `seeds/`, for fuzzing to start from.

use std::collections::BTreeMap;
use std::fs;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    for folder in ["seeds/package", "seeds/picture", "seeds/sound"] {
        fs::create_dir_all(folder)?;
    }

    let manifest = b"id = 'com.example.seed'\nname = 'Seed'\nversion = 1\n";
    let files = BTreeMap::from([
        ("app".into(), b"\x7fELF".to_vec()),
        ("assets/a".into(), b"a".to_vec()),
    ]);
    let key = rd_package::SigningKey::from_bytes(&[7; 32]);
    let package = rd_package::build(manifest, &files, &key)?;
    // The archive alone: the fuzzer signs it itself.
    fs::write("seeds/package/archive", &package[..package.len() - 104])?;

    let grey = vec![128; 24 * 16];
    let mut jpeg = Vec::new();
    jpeg_encoder::Encoder::new(&mut jpeg, 80).encode(
        &grey,
        24,
        16,
        jpeg_encoder::ColorType::Luma,
    )?;
    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, 24, 16);
    encoder.set_color(png::ColorType::Grayscale);
    encoder.write_header()?.write_image_data(&grey)?;
    let bmp = rd_picture::Picture::decode(&png)
        .ok_or("no picture")?
        .encode();
    for (name, file) in [("jpeg", jpeg), ("png", png), ("bmp", bmp)] {
        fs::write(format!("seeds/picture/{name}"), file)?;
    }

    // A tenth of a second of silence: 8 kHz, one channel, 16 bits.
    let mut wav = b"RIFF".to_vec();
    wav.extend(1636_u32.to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16_u32.to_le_bytes());
    for half in [1_u16, 1] {
        wav.extend(half.to_le_bytes());
    }
    for word in [8000_u32, 16000] {
        wav.extend(word.to_le_bytes());
    }
    for half in [2_u16, 16] {
        wav.extend(half.to_le_bytes());
    }
    wav.extend(b"data");
    wav.extend(1600_u32.to_le_bytes());
    wav.extend([0; 1600]);
    fs::write("seeds/sound/wav", wav)?;
    Ok(())
}
