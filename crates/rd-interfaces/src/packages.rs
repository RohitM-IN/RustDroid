//! The `packages` interface.

use super::*;

pub const NAME: &str = "rustdroid.packages";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Installed {
    pub id: String,
    pub name: String,
    /// The symbol of the icon pack it asked for; empty for none.
    pub icon: String,
    pub version: u32,
    /// The user it runs as.
    pub uid: u32,
    /// What it may ask the user for.
    pub permissions: Vec<String>,
    /// It came with the system image, and cannot be removed.
    pub system: bool,
    /// It may read, change and delete the shared files.
    pub shared_files: bool,
    /// It may use the network.
    pub internet: bool,
    /// Others may hand it text.
    pub takes_text: bool,
    /// It can be opened on a shared file.
    pub takes_files: bool,
    /// The endings of the files it opens; any if there are none.
    pub file_types: Vec<String>,
    /// Themes and icons only: there is nothing to run.
    pub looks_only: bool,
}

methods!("rustdroid.packages" version 9 {
    // Installs or updates from the package file sent with the call.
    Install = 0 (()) -> Installed;
    Remove = 1 (String) -> ();
    List = 2 (()) -> Vec<Installed>;
});
