//! The application's own files, the shared folder, and opening a file elsewhere.

use super::Device;
use crate::Storage;
use rd_interfaces::apps;
use rd_service::connect;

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

    /// Offers a file in the shared folder or on the SD card to other applications: the user
    /// chooses which opens it, if any. For applications whose manifest says `shared_files`.
    pub fn open_with(&mut self, path: &str) {
        crate::share::ask(crate::share::Handed::File(path.into()));
    }

    /// The file this application was just opened on, given once.
    pub fn opened(&mut self) -> Option<std::path::PathBuf> {
        let found = connect(apps::NAME)
            .and_then(|mut apps| Ok(apps.invoke::<apps::TakeFile>(&())?))
            .ok()??;
        Some(found.into())
    }
}
