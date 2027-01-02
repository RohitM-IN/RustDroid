//! The application's own files, the shared folder, and opening a file elsewhere.

use super::Device;
use crate::Storage;
use rd_interfaces::apps;
use rd_service::connect;
use std::fs;
use std::os::fd::AsFd;

impl Device {
    /// What this application keeps between runs.
    pub fn storage(&self) -> Storage {
        Storage::at("/data")
    }

    /// The folder applications share, for one whose manifest says `shared_files`.
    pub fn shared(&self) -> Option<Storage> {
        let shared = std::path::Path::new("/shared");
        shared.is_dir().then(|| Storage::at(shared))
    }

    /// Offers a file to other applications: the user chooses which opens it, if any. One
    /// that cannot read it where it is gets a copy.
    pub fn open_with(&mut self, path: &str) {
        crate::share::ask(crate::share::Handed::File(path.into()));
    }

    /// The file this application was just opened on, given once. A copy, unless both it and
    /// the sender have `shared_files`, is kept in storage until the next one.
    pub fn opened(&mut self) -> Option<std::path::PathBuf> {
        let mut apps = connect(apps::NAME).ok()?;
        let opening = apps.invoke::<apps::TakeFile>(&()).ok()??;
        if let Some(path) = opening.path {
            return Some(path.into());
        }
        // Hidden, so it is not among the application's own names.
        let folder = self.storage().directory().join(".opened");
        let _ = fs::remove_dir_all(&folder);
        let name = std::path::Path::new(&opening.name).file_name()?;
        let path = folder.join(name);
        let copied = (|| {
            fs::create_dir_all(&folder)?;
            let file = fs::File::create(&path)?;
            apps.invoke_with_files::<apps::CopyFile>(&(), &[file.as_fd()])?;
            Ok::<_, rd_service::Error>(())
        })();
        if let Err(error) = copied {
            println!("[APP] cannot open {}: {error}", opening.name);
            return None;
        }
        Some(path)
    }
}
