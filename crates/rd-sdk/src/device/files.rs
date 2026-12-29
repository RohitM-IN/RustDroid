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

    /// Asks for `app` to be opened on a file in the shared folder or on the SD card. Only
    /// Files may.
    pub fn open_in(&mut self, app: &str, path: &str) -> bool {
        let asked = connect(apps::NAME).and_then(|mut apps| {
            Ok(apps.invoke::<apps::OpenFile>(&(app.to_owned(), path.to_owned()))?)
        });
        asked.is_ok()
    }

    /// The file this application was just opened on, given once.
    pub fn opened(&mut self) -> Option<std::path::PathBuf> {
        let found = connect(apps::NAME)
            .and_then(|mut apps| Ok(apps.invoke::<apps::TakeFile>(&())?))
            .ok()??;
        Some(found.into())
    }
}
