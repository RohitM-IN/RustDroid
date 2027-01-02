//! Keeping a picture of the screen in the shared folder.

use rd_buffer::Buffer;
use rd_interfaces::window;
use rd_service::{Client, Error};
use std::fs::{self, File, Permissions};
use std::io::{self, BufWriter, Write};
use std::os::fd::AsFd;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

const FOLDER: &str = "/data/shared/Screenshots";

/// The first unused name, made empty.
fn create() -> io::Result<(PathBuf, File)> {
    let folder = Path::new(FOLDER);
    if !folder.is_dir() {
        // Made under a hidden name and moved into place once the others who share files may
        // enter it, as the folder above it: the index looks in as soon as it appears.
        let making = folder.with_file_name(".screenshots");
        let _ = fs::remove_dir(&making);
        fs::create_dir(&making)?;
        fs::set_permissions(&making, Permissions::from_mode(0o2770))?;
        fs::rename(&making, folder)?;
    }
    for number in 1..10_000 {
        let path = folder.join(format!("Screenshot {number}.png"));
        match File::create_new(&path) {
            Ok(file) => {
                file.set_permissions(Permissions::from_mode(0o660))?;
                return Ok((path, file));
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::other("too many screenshots"))
}

fn encode(into: File, (width, height): (u32, u32), pixels: &[u8]) -> io::Result<()> {
    // The screen's pixels are blue, green, red and one unused.
    let rgb: Vec<u8> = pixels
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|&[b, g, r, _]| [r, g, b])
        .collect();
    let mut out = BufWriter::new(into);
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_compression(png::Compression::Fast);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&rgb)?;
    writer.finish()?;
    out.flush()
}

/// Takes what is on screen now. Returns the file it was put in.
pub fn take(compositor: &mut Client, size: (u32, u32)) -> Result<PathBuf, Error> {
    let buffer = Buffer::new(size.0, size.1)?;
    compositor.invoke_with_files::<window::Capture>(&(), &[buffer.as_fd()])?;
    let pixels = buffer.read()?;
    let (path, file) = create()?;
    if let Err(error) = encode(file, size, &pixels) {
        let _ = fs::remove_file(&path);
        return Err(error.into());
    }
    Ok(path)
}
