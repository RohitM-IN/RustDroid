//! What is installed, on disk. Each application is a directory named after its ID:
//!
//! ```text
//! <id>/manifest.toml  <id>/record  <id>/app  <id>/assets/...
//! ```
//!
//! A change is prepared under a name starting with `.` and then renamed into place in one step,
//! so that losing power leaves the old application or the new one, never a mixture. What is left
//! under such names is deleted at the next start.

use rd_interfaces::ids;
use rd_interfaces::packages::Installed;
use rd_package::{MANIFEST, Manifest, PROGRAM, Package, valid_id};
use rustix::fs::{CWD, RenameFlags, renameat_with};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, OpenOptions, Permissions};
use std::io::{self, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// Keeps a listing small enough for one reply.
const MAX_APPS: usize = 64;
/// Who signed the application and the user it runs as.
const RECORD: &str = "record";
/// The user ID the next new application gets. No ID is used twice, so that a new application
/// cannot come to own files a removed one left behind.
const NEXT_UID: &str = "next-uid";

struct App {
    manifest: Manifest,
    developer: [u8; 32],
    uid: u32,
}

impl App {
    fn describe(&self, system: bool) -> Installed {
        Installed {
            id: self.manifest.id.clone(),
            name: self.manifest.name.clone(),
            icon: self.manifest.icon.clone(),
            version: self.manifest.version,
            uid: self.uid,
            permissions: self
                .manifest
                .permissions
                .iter()
                .map(|p| p.name().to_owned())
                .collect(),
            system,
            shared_files: self.manifest.shared_files,
            internet: self.manifest.internet,
            takes_text: self.manifest.takes_text,
            takes_files: self.manifest.takes_files,
            file_types: self.manifest.file_types.clone(),
            looks_only: self.manifest.looks_only(),
        }
    }
}

/// What may replace an application that is already installed.
#[derive(Clone, Copy, PartialEq)]
enum Replace {
    /// A later version from the same developer.
    Update,
    /// The same or a later version from the same developer, for one being worked on.
    Reinstall,
    /// Anything: it came with the system image.
    Anything,
}

pub struct Store {
    root: PathBuf,
    apps: BTreeMap<String, App>,
    next_uid: u32,
    /// Those that came with the system image.
    system: BTreeSet<String>,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Option<[u8; 32]> {
    let mut bytes = [0; 32];
    if text.len() != 64 || !text.is_ascii() {
        return None;
    }
    for (i, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(bytes)
}

fn load(directory: &Path) -> Option<App> {
    let manifest = Manifest::parse(&fs::read(directory.join(MANIFEST)).ok()?).ok()?;
    let record = fs::read_to_string(directory.join(RECORD)).ok()?;
    let (uid, developer) = record.trim().split_once(' ')?;
    let named = directory.file_name()?.to_str()? == manifest.id;
    named.then_some(App {
        manifest,
        uid: uid.parse().ok()?,
        developer: unhex(developer)?,
    })
}

/// Makes a file that everyone may read and only the service may change, and waits for the disk.
fn write(path: &Path, contents: &[u8], mode: u32) -> io::Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(contents)?;
    // Set afterwards, as creating applies the process's mask.
    file.set_permissions(Permissions::from_mode(mode))?;
    file.sync_all()
}

fn sync(directory: &Path) -> io::Result<()> {
    File::open(directory)?.sync_all()
}

fn directory(path: &Path) -> io::Result<()> {
    fs::create_dir(path)?;
    fs::set_permissions(path, Permissions::from_mode(0o755))
}

/// Fills an empty directory with an application.
fn unpack(into: &Path, package: &Package, uid: u32) -> io::Result<()> {
    directory(into)?;
    let mut directories = vec![into.to_path_buf()];
    for (path, contents) in &package.files {
        // `verify` allows only plain relative paths.
        let target = into.join(path);
        let mut missing: Vec<_> = target
            .ancestors()
            .skip(1)
            .take_while(|a| !a.exists())
            .map(Path::to_path_buf)
            .collect();
        while let Some(parent) = missing.pop() {
            directory(&parent)?;
            directories.push(parent);
        }
        let mode = if path == PROGRAM { 0o755 } else { 0o644 };
        write(&target, contents, mode)?;
    }
    write(&into.join(MANIFEST), package.manifest_bytes, 0o644)?;
    let record = format!("{uid} {}\n", hex(&package.developer));
    write(&into.join(RECORD), record.as_bytes(), 0o644)?;
    directories.iter().try_for_each(|d| sync(d))
}

impl Store {
    /// Reads what is installed under `root`, and clears away unfinished work.
    pub fn open(root: impl Into<PathBuf>) -> io::Result<Self> {
        let root = root.into();
        let mut apps = BTreeMap::new();
        for entry in fs::read_dir(&root)? {
            let entry = entry?;
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            if name.starts_with('.') {
                if entry.file_type()?.is_dir() {
                    fs::remove_dir_all(entry.path())?;
                } else {
                    fs::remove_file(entry.path())?;
                }
            } else if name != NEXT_UID {
                match load(&entry.path()) {
                    Some(app) => {
                        apps.insert(name, app);
                    }
                    None => println!("[PACKAGES] {name} is damaged"),
                }
            }
        }
        let stored = fs::read_to_string(root.join(NEXT_UID))
            .ok()
            .and_then(|text| text.trim().parse().ok())
            .unwrap_or(0);
        let used = apps.values().map(|a: &App| a.uid + 1).max().unwrap_or(0);
        let next_uid = ids::FIRST_INSTALLED.max(stored).max(used);
        Ok(Self {
            root,
            apps,
            next_uid,
            system: BTreeSet::new(),
        })
    }

    pub fn list(&self) -> Vec<Installed> {
        self.apps
            .iter()
            .map(|(id, app)| app.describe(self.system.contains(id)))
            .collect()
    }

    /// Records that a user ID is taken before anything is given to it.
    fn take_uid(&mut self) -> io::Result<u32> {
        let uid = self.next_uid;
        let next = uid
            .checked_add(1)
            .ok_or_else(|| io::Error::other("no user IDs left"))?;
        let temporary = self.root.join(".next-uid");
        let _ = fs::remove_file(&temporary);
        write(&temporary, next.to_string().as_bytes(), 0o644)?;
        fs::rename(&temporary, self.root.join(NEXT_UID))?;
        sync(&self.root)?;
        self.next_uid = next;
        Ok(uid)
    }

    /// Installs a new application, or updates one with a later version from the same developer.
    pub fn install(&mut self, bytes: &[u8]) -> Result<Installed, String> {
        self.place(bytes, Replace::Update)
    }

    /// Installs a package attached to the boot image by a developer. Unlike `install`, the same
    /// version may be installed again. `None` if it is already there unchanged.
    pub fn sideload(&mut self, bytes: &[u8]) -> Result<Option<Installed>, String> {
        if self.holds(bytes)? {
            return Ok(None);
        }
        self.place(bytes, Replace::Reinstall).map(Some)
    }

    /// Whether exactly this package's contents are installed.
    fn holds(&self, bytes: &[u8]) -> Result<bool, String> {
        let package = rd_package::verify(bytes).map_err(|e| e.to_string())?;
        let target = self.root.join(&package.manifest.id);
        let same = |name: &str, contents: &[u8]| {
            fs::read(target.join(name)).is_ok_and(|found| found == contents)
        };
        Ok(self.apps.contains_key(&package.manifest.id)
            && same(MANIFEST, package.manifest_bytes)
            && package.files.iter().all(|(path, c)| same(path, c)))
    }

    /// Installs an application that came with the system image, replacing whatever has its ID:
    /// the image is trusted more than anything on the data partition. `None` if already there.
    pub fn install_bundled(&mut self, bytes: &[u8]) -> Result<Option<Installed>, String> {
        if self.holds(bytes)? {
            let package = rd_package::verify(bytes).map_err(|e| e.to_string())?;
            self.system.insert(package.manifest.id);
            return Ok(None);
        }
        let mut installed = self.place(bytes, Replace::Anything)?;
        self.system.insert(installed.id.clone());
        installed.system = true;
        Ok(Some(installed))
    }

    fn place(&mut self, bytes: &[u8], replace: Replace) -> Result<Installed, String> {
        let package = rd_package::verify(bytes).map_err(|e| e.to_string())?;
        let id = package.manifest.id.clone();
        let target = self.root.join(&id);
        let trusted = replace == Replace::Anything;
        let update = match self.apps.get(&id) {
            Some(old) if trusted => Some(old.uid),
            Some(old) if old.developer != package.developer => {
                return Err("signed by a different developer".into());
            }
            Some(old)
                if package.manifest.version < old.manifest.version
                    || (package.manifest.version == old.manifest.version
                        && replace == Replace::Update) =>
            {
                return Err(format!(
                    "version {} is already installed",
                    old.manifest.version
                ));
            }
            Some(old) => Some(old.uid),
            // Its developer is unknown, so nothing may replace it.
            None if target.exists() && !trusted => return Err("damaged; remove it first".into()),
            None if self.apps.len() >= MAX_APPS => return Err("too many applications".into()),
            None => None,
        };
        let failed = |e: io::Error| format!("cannot install: {e}");
        let uid = match update {
            Some(uid) => uid,
            None => self.take_uid().map_err(failed)?,
        };

        let exists = target.exists();
        let staging = self.root.join(format!(".staging-{id}"));
        let placed = (|| {
            if staging.exists() {
                fs::remove_dir_all(&staging)?;
            }
            unpack(&staging, &package, uid)?;
            if exists {
                // Swaps the two in one step; the old one is then under the staging name.
                renameat_with(CWD, &staging, CWD, &target, RenameFlags::EXCHANGE)?;
            } else {
                fs::rename(&staging, &target)?;
            }
            sync(&self.root)
        })();
        // The old application, or what was written before a failure.
        if staging.exists()
            && let Err(e) = fs::remove_dir_all(&staging)
        {
            println!("[PACKAGES] cannot clear {}: {e}", staging.display());
        }
        placed.map_err(failed)?;

        let app = App {
            manifest: package.manifest,
            developer: package.developer,
            uid,
        };
        let installed = app.describe(self.system.contains(&id));
        self.apps.insert(id, app);
        Ok(installed)
    }

    pub fn remove(&mut self, id: &str) -> Result<(), String> {
        // Checked first: the ID becomes part of a path.
        if !valid_id(id) || !self.root.join(id).is_dir() {
            return Err("not installed".into());
        }
        if self.system.contains(id) {
            return Err("part of the system".into());
        }
        let trash = self.root.join(format!(".trash-{id}"));
        let failed = |e: io::Error| format!("cannot remove: {e}");
        if trash.exists() {
            fs::remove_dir_all(&trash).map_err(failed)?;
        }
        fs::rename(self.root.join(id), &trash).map_err(failed)?;
        sync(&self.root).map_err(failed)?;
        self.apps.remove(id);
        // It is gone already; what remains is cleared at the next start.
        if let Err(e) = fs::remove_dir_all(&trash) {
            println!("[PACKAGES] cannot clear {}: {e}", trash.display());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rd_package::SigningKey;

    fn package(version: u32, seed: u8) -> Vec<u8> {
        let manifest = format!(
            "id = 'com.example.a'\nname = 'A'\nversion = {version}\npermissions = ['storage-info']"
        );
        let files = BTreeMap::from([
            (PROGRAM.to_owned(), b"\x7fELF".to_vec()),
            (format!("assets/v/{version}"), vec![1]),
        ]);
        let key = SigningKey::from_bytes(&[seed; 32]);
        rd_package::build(manifest.as_bytes(), &files, &key).unwrap()
    }

    /// An empty directory of its own.
    fn root(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("rd-store-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        path
    }

    fn names(directory: &Path) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(directory)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn applications_are_installed_updated_and_kept() {
        let root = root("update");
        let mut store = Store::open(&root).unwrap();
        let first = store.install(&package(1, 1)).unwrap();
        assert_eq!(first.uid, ids::FIRST_INSTALLED);
        assert_eq!(first.permissions, ["storage-info"]);
        let program = fs::metadata(root.join("com.example.a/app")).unwrap();
        assert_eq!(program.permissions().mode() & 0o777, 0o755);

        let second = store.install(&package(2, 1)).unwrap();
        assert_eq!((second.version, second.uid), (2, first.uid));
        assert_eq!(names(&root), ["com.example.a", NEXT_UID]);
        assert_eq!(names(&root.join("com.example.a/assets/v")), ["2"]);
        assert_eq!(Store::open(&root).unwrap().list(), [second]);
    }

    #[test]
    fn updates_must_be_newer_and_from_the_same_developer() {
        let root = root("refuse");
        let mut store = Store::open(&root).unwrap();
        store.install(&package(2, 1)).unwrap();
        for bad in [
            package(1, 1),
            package(2, 1),
            package(3, 2),
            b"junk".to_vec(),
        ] {
            assert!(store.install(&bad).is_err());
        }
        assert_eq!(store.list()[0].version, 2);
        assert_eq!(names(&root), ["com.example.a", NEXT_UID]);
    }

    #[test]
    fn bundled_applications_replace_what_is_there_once() {
        let root = root("bundled");
        let mut store = Store::open(&root).unwrap();
        let first = store.install(&package(5, 1)).unwrap();
        let bundled = store.install_bundled(&package(1, 2)).unwrap().unwrap();
        assert_eq!((bundled.version, bundled.uid), (1, first.uid));
        assert_eq!(store.install_bundled(&package(1, 2)).unwrap(), None);
        assert!(store.list()[0].system);
        assert!(store.remove("com.example.a").is_err());
    }

    #[test]
    fn a_removed_application_does_not_pass_on_its_user() {
        let root = root("remove");
        let mut store = Store::open(&root).unwrap();
        let first = store.install(&package(1, 1)).unwrap();
        store.remove("com.example.a").unwrap();
        assert!(store.remove("com.example.a").is_err());
        assert!(store.remove("..").is_err());
        assert_eq!(names(&root), [NEXT_UID]);

        let mut store = Store::open(&root).unwrap();
        assert!(store.install(&package(1, 2)).unwrap().uid > first.uid);
    }

    #[test]
    fn unfinished_work_is_cleared_and_damage_is_not_overwritten() {
        let root = root("unfinished");
        fs::create_dir_all(root.join(".staging-com.example.a/assets")).unwrap();
        fs::create_dir_all(root.join(".trash-com.example.b")).unwrap();
        fs::write(root.join(".next-uid"), "9").unwrap();
        let store = Store::open(&root).unwrap();
        assert!(store.list().is_empty());
        assert!(names(&root).is_empty());

        fs::create_dir(root.join("com.example.a")).unwrap();
        let mut store = Store::open(&root).unwrap();
        assert!(store.install(&package(1, 1)).is_err());
        store.remove("com.example.a").unwrap();
        store.install(&package(1, 1)).unwrap();
    }
    #[test]
    fn a_developer_may_reinstall_but_not_downgrade_or_take_over() {
        let root = root("sideload");
        let mut store = Store::open(&root).unwrap();
        let first = store.sideload(&package(2, 1)).unwrap().unwrap();
        assert!(!first.system);
        assert_eq!(store.sideload(&package(2, 1)).unwrap(), None);
        assert!(store.sideload(&package(1, 1)).is_err());
        assert!(store.sideload(&package(3, 9)).is_err());
        assert_eq!(
            store.sideload(&package(3, 1)).unwrap().unwrap().uid,
            first.uid
        );
    }
}
