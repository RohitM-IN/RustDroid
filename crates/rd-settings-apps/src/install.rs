//! Installing a package file from shared storage: what it asks for is shown first, and what is
//! installed is exactly what was shown.

use rd_package::{MAX_PACKAGE, Manifest};
use rd_settings_kit::{Error, Icon, Outcome, Panel, Row, Section, group, permission_name};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

/// Where packages are looked for: the shared folder, where downloads go, and the SD card.
const PLACES: [&str; 2] = ["/data/shared", "/sdcard"];
/// Folders within folders looked into.
const DEPTH: usize = 2;
const MOST: usize = 64;

fn walk(directory: &Path, depth: usize, found: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        if found.len() >= MOST || entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        // Links are not followed.
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let path = entry.path();
        if kind.is_dir() && depth < DEPTH {
            walk(&path, depth + 1, found);
        } else if kind.is_file() && path.extension().is_some_and(|e| e == "rdpkg") {
            found.push(path);
        }
    }
}

/// The page listing the packages there are.
#[derive(Default)]
pub struct Packages {
    found: Vec<PathBuf>,
}

impl Panel for Packages {
    fn title(&self) -> String {
        "Install a package".into()
    }

    fn load(&mut self) -> Result<(), Error> {
        self.found.clear();
        for place in PLACES {
            walk(Path::new(place), 0, &mut self.found);
        }
        self.found.sort();
        Ok(())
    }

    fn sections(&self) -> Vec<Section> {
        if self.found.is_empty() {
            let none = "Download one, or put it in the shared folder or on the SD card";
            return group(vec![Row::new("No packages found", none)]);
        }
        let rows = self.found.iter().filter_map(|path| {
            let name = path.file_name()?.to_string_lossy().into_owned();
            let folder = path.parent()?.display().to_string();
            Some(
                Row::new(name, folder)
                    .icon(Icon::Apps)
                    .opens(format!("apps/install{}", path.display())),
            )
        });
        group(rows.collect())
    }
}

/// A package file that has been read, and found to be what it says.
struct Opened {
    bytes: Vec<u8>,
    manifest: Manifest,
    developer: [u8; 32],
}

fn read(path: &Path) -> Result<Opened, String> {
    let plain = PLACES.iter().any(|place| path.starts_with(place))
        && !path.components().any(|part| part.as_os_str() == "..");
    let about = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if !plain || !about.is_file() {
        return Err("not a file that can be installed".into());
    }
    let mut bytes = Vec::new();
    // One byte over the limit, so that `verify` sees it was too large.
    let file = fs::File::open(path).map_err(|e| e.to_string())?;
    file.take(MAX_PACKAGE as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    let package = rd_package::verify(&bytes).map_err(|e| e.to_string())?;
    let (manifest, developer) = (package.manifest.clone(), package.developer);
    Ok(Opened {
        bytes,
        manifest,
        developer,
    })
}

/// The page of one package.
pub struct Package {
    path: PathBuf,
    /// Read once, so that a file changed afterwards is not what gets installed.
    read: Option<Result<Opened, String>>,
    /// The version installed, if the application is.
    installed: Option<u32>,
    /// How installing went.
    note: Option<String>,
}

impl Package {
    pub fn new(path: &str) -> Self {
        Self {
            path: Path::new("/").join(path),
            read: None,
            installed: None,
            note: None,
        }
    }
}

/// What the application may do once installed, without asking or when it first asks.
fn asks(manifest: &Manifest) -> Vec<Row> {
    let mut rows = Vec::new();
    if manifest.internet {
        rows.push(Row::new("Internet", "Given on install"));
    }
    if manifest.shared_files {
        rows.push(Row::new("Shared files", "Read, change and delete them"));
    }
    for permission in &manifest.permissions {
        rows.push(Row::new(
            permission_name(permission.name()),
            "Asks when first used",
        ));
    }
    if rows.is_empty() {
        rows.push(Row::new("Nothing", "It asks for no access"));
    }
    rows
}

/// Enough of a developer's key to tell two apart by eye.
fn fingerprint(key: &[u8; 32]) -> String {
    let pair = |bytes: &[u8]| bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
    key[..8].chunks(2).map(pair).collect::<Vec<_>>().join(" ")
}

impl Panel for Package {
    fn title(&self) -> String {
        match &self.read {
            Some(Ok(package)) => package.manifest.name.clone(),
            _ => "Package".into(),
        }
    }

    fn load(&mut self) -> Result<(), Error> {
        let read = self.read.get_or_insert_with(|| read(&self.path));
        if let Ok(package) = read {
            let all = crate::system::installed()?;
            let found = all.into_iter().find(|a| a.id == package.manifest.id);
            self.installed = found.map(|a| a.version);
        }
        Ok(())
    }

    fn sections(&self) -> Vec<Section> {
        let package = match &self.read {
            Some(Ok(package)) => package,
            Some(Err(why)) => return group(vec![Row::new("Cannot be installed", why.as_str())]),
            None => return Vec::new(),
        };
        let manifest = &package.manifest;
        let version = manifest.version;
        let install = match self.installed {
            None => Row::new("Install", format!("Version {version}")).does("install"),
            Some(old) if old < version => {
                Row::new("Update", format!("Version {old} to {version}")).does("install")
            }
            Some(old) => Row::new("Installed", format!("Version {old}")),
        };
        let mut first = vec![install];
        if let Some(note) = &self.note {
            first.push(Row::new("Not installed", note.as_str()));
        }
        let from = vec![
            Row::new("Developer not verified", fingerprint(&package.developer)),
            Row::new("ID", manifest.id.as_str()),
        ];
        vec![
            Section::new("", first),
            Section::new("It will have", asks(manifest)),
            Section::new("From", from),
        ]
    }

    fn act(&mut self, command: &str) -> Result<Outcome, Error> {
        if command == "install"
            && let Some(Ok(package)) = &self.read
        {
            self.note = crate::system::install(&package.bytes)
                .err()
                .map(|e| e.to_string());
            if self.note.is_none() {
                self.installed = Some(package.manifest.version);
            }
        }
        Ok(Outcome::Stay)
    }
}
