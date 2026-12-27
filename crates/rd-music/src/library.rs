//! The tracks: every WAV file in the places applications share.

use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// Folders within folders looked into.
const DEPTH: usize = 4;
const MOST: usize = 500;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Track {
    pub path: PathBuf,
    pub title: String,
    /// The folder it is in.
    pub folder: String,
    /// 0 if the file does not say.
    pub ms: u64,
}

/// How long a WAV file plays, from the sizes in its headers.
fn length(path: &Path) -> Option<u64> {
    let mut file = File::open(path).ok()?;
    let size = file.metadata().ok()?.len();
    file.seek(SeekFrom::Start(12)).ok()?;
    let mut bytes_a_second = 0;
    for _ in 0..16 {
        let mut chunk = [0; 8];
        file.read_exact(&mut chunk).ok()?;
        let long = u64::from(u32::from_le_bytes(chunk[4..].try_into().ok()?));
        let mut skip = long + (long & 1);
        if &chunk[..4] == b"fmt " && long >= 16 {
            let mut format = [0; 12];
            file.read_exact(&mut format).ok()?;
            bytes_a_second = u64::from(u32::from_le_bytes(format[8..].try_into().ok()?));
            skip -= 12;
        } else if &chunk[..4] == b"data" {
            let left = size.saturating_sub(file.stream_position().ok()?);
            return (long.min(left) * 1000).checked_div(bytes_a_second);
        }
        file.seek(SeekFrom::Current(i64::try_from(skip).ok()?))
            .ok()?;
    }
    None
}

fn walk(directory: &Path, depth: usize, found: &mut Vec<Track>) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        // Hidden ones include the recycle bin.
        if found.len() >= MOST || name.to_string_lossy().starts_with('.') {
            continue;
        }
        // Links are not followed.
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() && depth < DEPTH {
            walk(&path, depth + 1, found);
        } else if kind.is_file()
            && path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("wav"))
        {
            let text = |part: Option<&std::ffi::OsStr>| {
                part.map_or_else(String::new, |p| p.to_string_lossy().into_owned())
            };
            found.push(Track {
                title: text(path.file_stem()).trim().to_owned(),
                folder: text(directory.file_name()),
                ms: length(&path).unwrap_or(0),
                path,
            });
        }
    }
}

/// The tracks under the `roots`, by title.
pub fn tracks(roots: &[&str]) -> Vec<Track> {
    let mut found = Vec::new();
    for root in roots {
        walk(Path::new(root), 0, &mut found);
    }
    found.sort_by_key(|t| (t.title.to_lowercase(), t.path.clone()));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_visible_sound_files_are_listed_by_title() {
        let root = std::env::temp_dir().join(format!("rd-music-{}", std::process::id()));
        for file in ["b.wav", "deep/A.WAV", ".trash/c.wav", "notes.txt"] {
            let path = root.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, b"").unwrap();
        }
        let found = tracks(&[root.to_str().unwrap(), "/nowhere"]);
        let titles: Vec<_> = found.iter().map(|t| t.title.as_str()).collect();
        assert_eq!(titles, ["A", "b"]);
        assert_eq!(found[0].folder, "deep");

        // Half a second of 8 kHz mono.
        let mut wav =
            b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x80\x3e\0\0".to_vec();
        wav.extend(b"\x02\0\x10\0data\x40\x1f\0\0");
        wav.resize(wav.len() + 8000, 0);
        fs::write(root.join("b.wav"), wav).unwrap();
        assert_eq!(length(&root.join("b.wav")), Some(500));
        fs::remove_dir_all(root).unwrap();
    }
}
