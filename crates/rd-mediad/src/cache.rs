//! Keeps the thumbnails within the room they are allowed.

use std::fs;
use std::io;
use std::path::Path;
use std::time::SystemTime;

/// If the files in `folder` take more than `most` bytes, removes those made longest ago until
/// they take no more than seven eighths of it, so that this is not done for every file made.
/// Gives the bytes they then take.
pub fn trim(folder: &Path, most: u64) -> io::Result<u64> {
    let mut files: Vec<_> = fs::read_dir(folder)?
        .flatten()
        .filter_map(|entry| {
            let about = entry.metadata().ok()?;
            let made = about.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            Some((made, about.len(), entry.path()))
        })
        .collect();
    let mut taken: u64 = files.iter().map(|(_, size, _)| size).sum();
    if taken <= most {
        return Ok(taken);
    }
    files.sort();
    for (_, size, path) in files {
        if taken <= most - most / 8 {
            break;
        }
        // An empty one takes no room, and saves reading its file again.
        if size > 0 && fs::remove_file(path).is_ok() {
            taken -= size;
        }
    }
    Ok(taken)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::time::Duration;

    #[test]
    fn the_oldest_go_when_there_is_no_room() {
        let folder = std::env::temp_dir().join(format!("rd-mediad-cache-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        for (age, name, size) in [
            (4, "none", 0),
            (3, "old", 40),
            (2, "middle", 40),
            (1, "new", 40),
        ] {
            let path = folder.join(name);
            fs::write(&path, vec![0; size]).unwrap();
            let made = SystemTime::now() - Duration::from_secs(age * 60);
            let file = File::options().write(true).open(path).unwrap();
            file.set_modified(made).unwrap();
        }
        assert_eq!(trim(&folder, 120).unwrap(), 120);
        assert_eq!(trim(&folder, 100).unwrap(), 80);
        assert!(!folder.join("old").exists());
        assert!(folder.join("middle").exists() && folder.join("none").exists());
        fs::remove_dir_all(folder).unwrap();
    }
}
