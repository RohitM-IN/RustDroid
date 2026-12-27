//! What an application keeps between runs: named files in the one directory it can write to.

use std::io::{self, Read, Write};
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

    pub fn has(&self, name: &str) -> bool {
        self.path(name)
            .is_ok_and(|path| fs::symlink_metadata(path).is_ok())
    }

    pub fn create_folder(&self, name: &str) -> io::Result<()> {
        fs::create_dir(self.path(name)?)
    }

    /// Gives what is called `name` another name, never writing over anything.
    pub fn rename(&self, name: &str, to: &str) -> io::Result<()> {
        if self.has(to) {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        fs::rename(self.path(name)?, self.path(to)?)
    }

    /// Removes a file, or a folder with everything in it.
    pub fn remove_all(&self, name: &str) -> io::Result<()> {
        match self.folder(name) {
            Some(folder) => fs::remove_dir_all(folder.0),
            None => self.remove(name),
        }
    }

    /// `name`, or with a number added if something here has it already.
    pub fn free_name(&self, name: &str) -> String {
        let (stem, extension) = match name.rsplit_once('.') {
            Some((stem, extension)) if !stem.is_empty() => (stem, format!(".{extension}")),
            _ => (name, String::new()),
        };
        let mut free = name.to_owned();
        let mut at = 2;
        while self.has(&free) {
            free = format!("{stem} {at}{extension}");
            at += 1;
        }
        free
    }

    /// Copies a file or folder into `to`, which may be another place, writing over nothing.
    /// Links to folders, and hidden files, are left behind.
    pub fn copy(&self, name: &str, to: &Self) -> io::Result<()> {
        let from = self.path(name)?;
        if to.0.starts_with(&from) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "a folder cannot go inside itself",
            ));
        }
        let target = to.free_name(name);
        if let Some(folder) = self.folder(name) {
            to.create_folder(&target)?;
            let inner = Self(to.path(&target)?);
            for child in folder.names()? {
                folder.copy(&child, &inner)?;
            }
            return Ok(());
        }
        if !fs::metadata(&from)?.is_file() {
            return Ok(());
        }
        // Read and written by hand: the sandbox does not allow the kernel's own copying.
        let mut source = File::open(from)?;
        let mut copy = File::create_new(to.path(&target)?)?;
        let mut part = vec![0; 64 << 10];
        loop {
            let read = source.read(&mut part)?;
            if read == 0 {
                return copy.sync_all();
            }
            copy.write_all(&part[..read])?;
        }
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
        storage.write("f.txt", b"f").unwrap();
        let inside = storage.folder("in").unwrap();
        storage.copy("f.txt", &inside).unwrap();
        storage.copy("f.txt", &inside).unwrap();
        assert_eq!(inside.names().unwrap(), ["f 2.txt", "f.txt"]);
        assert!(storage.copy("in", &inside).is_err());
        assert!(storage.rename("f.txt", "in").is_err());
        storage.create_folder("more").unwrap();
        storage
            .copy("in", &storage.folder("more").unwrap())
            .unwrap();
        storage.remove_all("in").unwrap();
        assert_eq!(storage.names().unwrap(), ["f.txt", "more"]);
        fs::remove_dir_all(directory).unwrap();
    }
}
