//! What an application keeps between runs: named files in the one directory it can write to.

use std::io::{self, Write};
use std::path::PathBuf;
use std::{fs, fs::File};

pub struct Storage(PathBuf);

impl Storage {
    pub(crate) fn at(directory: impl Into<PathBuf>) -> Self {
        Self(directory.into())
    }

    /// A name is one file in the directory: no paths, and nothing hidden.
    fn path(&self, name: &str) -> io::Result<PathBuf> {
        if name.is_empty() || name.starts_with('.') || name.contains(['/', '\\']) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "not a file name",
            ));
        }
        Ok(self.0.join(name))
    }

    /// What was last written under `name`, if anything was.
    pub fn read(&self, name: &str) -> io::Result<Option<Vec<u8>>> {
        match fs::read(self.path(name)?) {
            Ok(found) => Ok(Some(found)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// Replaces what is under `name`. Being stopped part way leaves what was there before.
    pub fn write(&self, name: &str, contents: &[u8]) -> io::Result<()> {
        let target = self.path(name)?;
        let unfinished = self.0.join(format!(".{name}"));
        // One left part way by another application cannot be written over, only removed.
        let _ = fs::remove_file(&unfinished);
        let mut file = File::create(&unfinished)?;
        file.write_all(contents)?;
        file.sync_all()?;
        fs::rename(unfinished, target)
    }

    pub fn remove(&self, name: &str) -> io::Result<()> {
        match fs::remove_file(self.path(name)?) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            done => done,
        }
    }

    /// How many bytes are under `name`.
    pub fn size(&self, name: &str) -> Option<u64> {
        fs::metadata(self.path(name).ok()?).ok().map(|m| m.len())
    }

    /// The folder called `name` in this one. A link is not followed into.
    pub fn folder(&self, name: &str) -> Option<Self> {
        let path = self.path(name).ok()?;
        let found = fs::symlink_metadata(&path).ok()?;
        found.is_dir().then_some(Self(path))
    }

    /// `stem.extension`, or with a number added so that nothing is written over.
    pub fn unused(&self, stem: &str, extension: &str) -> String {
        let mut name = format!("{stem}.{extension}");
        let mut at = 2;
        while self.size(&name).is_some() {
            name = format!("{stem} {at}.{extension}");
            at += 1;
        }
        name
    }

    /// The names of everything kept, in order.
    pub fn names(&self) -> io::Result<Vec<String>> {
        let mut names = Vec::new();
        for entry in fs::read_dir(&self.0)? {
            if let Ok(name) = entry?.file_name().into_string()
                && !name.starts_with('.')
            {
                names.push(name);
            }
        }
        names.sort();
        Ok(names)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_written_is_read_and_names_cannot_leave_the_directory() {
        let directory = std::env::temp_dir().join(format!("rd-storage-{}", std::process::id()));
        fs::create_dir_all(&directory).unwrap();
        let storage = Storage::at(&directory);
        assert_eq!(storage.read("a").unwrap(), None);
        storage.write("a", b"one").unwrap();
        storage.write("a", b"two").unwrap();
        assert_eq!(storage.read("a").unwrap().unwrap(), b"two");
        assert_eq!(storage.names().unwrap(), ["a"]);
        storage.remove("a").unwrap();
        storage.remove("a").unwrap();
        assert!(storage.names().unwrap().is_empty());
        fs::create_dir(directory.join("in")).unwrap();
        assert!(storage.folder("in").is_some());
        assert!(storage.folder("..").is_none());
        for name in ["", ".a", "../a", "a/b"] {
            assert!(storage.write(name, b"").is_err(), "{name}");
        }
        fs::remove_dir_all(directory).unwrap();
    }
}
