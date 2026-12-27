//! A history on disk: a file of lines, and the one before it. Together they never exceed twice
//! the limit.

use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

pub struct Rotating {
    current: PathBuf,
    previous: PathBuf,
    file: File,
    size: usize,
    limit: usize,
}

impl Rotating {
    /// Opens `<directory>/<name>`, and returns what is stored, oldest first.
    pub fn open(directory: &Path, name: &str, limit: usize) -> io::Result<(Self, String)> {
        let current = directory.join(name);
        let previous = directory.join(format!("{name}.old"));
        let mut lines = read(&previous)?;
        let newest = read(&current)?;
        lines += &newest;
        let file = append_to(&current)?;
        let mut this = Self {
            size: file.metadata()?.len() as usize,
            current,
            previous,
            file,
            limit,
        };
        // Ends a line cut short by power loss, so that the next one is not joined to it.
        if !newest.is_empty() && !newest.ends_with('\n') {
            this.append("\n", false)?;
        }
        Ok((this, lines))
    }

    pub fn append(&mut self, line: &str, sync: bool) -> io::Result<()> {
        if self.size + line.len() > self.limit && self.size > 0 {
            fs::rename(&self.current, &self.previous)?;
            self.file = append_to(&self.current)?;
            self.size = 0;
        }
        // Counted first: a failed write may still have stored some of it.
        self.size += line.len();
        self.file.write_all(line.as_bytes())?;
        if sync {
            self.file.sync_data()?;
        }
        Ok(())
    }
}

fn append_to(path: &Path) -> io::Result<File> {
    File::options().append(true).create(true).open(path)
}

fn read(path: &Path) -> io::Result<String> {
    match fs::read(path) {
        Ok(bytes) => Ok(String::from_utf8_lossy(&bytes).into_owned()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_are_kept_bounded_and_read_back() {
        let directory = std::env::temp_dir().join(format!("rd-logd-{}", std::process::id()));
        let _ = fs::remove_dir_all(&directory);
        fs::create_dir_all(&directory).unwrap();
        let (mut file, stored) = Rotating::open(&directory, "log", 10).unwrap();
        assert_eq!(stored, "");
        for line in ["one\n", "two\n", "three\n", "four\n", "cut"] {
            file.append(line, false).unwrap();
        }
        let (_, stored) = Rotating::open(&directory, "log", 10).unwrap();
        assert_eq!(stored, "three\nfour\ncut");
        let (_, stored) = Rotating::open(&directory, "log", 10).unwrap();
        assert_eq!(stored, "three\nfour\ncut\n");
        for name in ["log", "log.old"] {
            let size = fs::metadata(directory.join(name)).map_or(0, |m| m.len());
            assert!(size <= 10, "{name}: {size}");
        }
        fs::remove_dir_all(&directory).unwrap();
    }
}
