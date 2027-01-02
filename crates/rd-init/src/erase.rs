//! Factory reset. It is asked for by leaving a mark on the data partition and restarting, and
//! done before anything else starts, so that nothing holds what is being erased. The mark is
//! removed last: a reset cut short by losing power goes on at the next start.

use std::path::Path;
use std::{fs, io};

pub const DATA: &str = "/data";
const MARK: &str = ".erase";
/// The file system's own.
const KEPT: &str = "lost+found";

/// Marks the partition at `data` to be erased at the next start.
pub fn ask(data: &Path) -> io::Result<()> {
    fs::File::create(data.join(MARK))?.sync_all()?;
    fs::File::open(data)?.sync_all()
}

/// Erases it, if that was asked for. Says whether it did.
pub fn finish(data: &Path) -> io::Result<bool> {
    let mark = data.join(MARK);
    if !mark.exists() {
        return Ok(false);
    }
    for entry in fs::read_dir(data)? {
        let entry = entry?;
        if entry.file_name() == MARK || entry.file_name() == KEPT {
            continue;
        }
        // A link is removed itself, and what it points to is left.
        if entry.file_type()?.is_dir() {
            fs::remove_dir_all(entry.path())?;
        } else {
            fs::remove_file(entry.path())?;
        }
    }
    fs::remove_file(mark)?;
    fs::File::open(data)?.sync_all()?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_marked_partition_is_erased() {
        let data = std::env::temp_dir().join(format!("rd-erase-{}", std::process::id()));
        fs::create_dir_all(data.join("apps/a.a")).unwrap();
        fs::create_dir_all(data.join(KEPT)).unwrap();
        fs::write(data.join("apps/a.a/record"), "x").unwrap();
        assert!(!finish(&data).unwrap());
        assert!(data.join("apps").exists());
        ask(&data).unwrap();
        assert!(finish(&data).unwrap());
        let left: Vec<_> = fs::read_dir(&data)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(left, [KEPT]);
        fs::remove_dir_all(data).unwrap();
    }
}
