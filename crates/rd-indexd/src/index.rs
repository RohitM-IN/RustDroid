//! What is in the watched folders, one folder at a time.

use nix::sys::inotify::{AddWatchFlags, InitFlags, Inotify, InotifyEvent, WatchDescriptor};
use rd_interfaces::index::Entry;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const MOST: usize = 20_000;
const DEEPEST: usize = 16;

#[derive(PartialEq)]
struct Child {
    name: String,
    folder: bool,
    size: u64,
    changed: u64,
}

struct Folder {
    watch: WatchDescriptor,
    children: Vec<Child>,
}

pub struct Index {
    inotify: Inotify,
    places: Vec<(PathBuf, String)>,
    folders: BTreeMap<PathBuf, Folder>,
    watches: HashMap<WatchDescriptor, PathBuf>,
    count: usize,
    version: u64,
}

fn seconds(time: io::Result<SystemTime>) -> u64 {
    time.ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |age| age.as_secs())
}

/// What is in `folder`, without what is hidden. Links are not followed.
fn read(folder: &Path, most: usize) -> Vec<Child> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut children: Vec<Child> = entries
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let name = entry.file_name().into_string().ok()?;
            if name.starts_with('.') {
                return None;
            }
            let found = entry.metadata().ok()?;
            Some(Child {
                name,
                folder: found.is_dir(),
                size: found.len(),
                changed: seconds(found.modified()),
            })
        })
        .take(most)
        .collect();
    children.sort_by(|a, b| a.name.cmp(&b.name));
    children
}

impl Index {
    /// Reads the `places`, each a folder and the name to give it, and starts watching them.
    pub fn new(places: &[(&str, &str)]) -> io::Result<Self> {
        let mut index = Self {
            inotify: Inotify::init(InitFlags::IN_CLOEXEC)?,
            places: places
                .iter()
                .map(|(folder, name)| (PathBuf::from(folder), (*name).to_owned()))
                .collect(),
            folders: BTreeMap::new(),
            watches: HashMap::new(),
            count: 0,
            // So that a restarted service never repeats a version.
            version: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |age| age.as_nanos() as u64),
        };
        for (folder, _) in index.places.clone() {
            index.refresh(&folder);
        }
        Ok(index)
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    pub fn entries(&self) -> Vec<Entry> {
        let mut entries = Vec::with_capacity(self.count);
        for (path, folder) in &self.folders {
            let Some((rest, name)) = self
                .places
                .iter()
                .find_map(|(place, name)| Some((path.strip_prefix(place).ok()?, name.as_str())))
            else {
                continue;
            };
            let within = Path::new(name).join(rest);
            entries.extend(folder.children.iter().filter_map(|child| {
                Some(Entry {
                    path: within.join(&child.name).to_str()?.to_owned(),
                    folder: child.folder,
                    size: child.size,
                    changed: child.changed,
                })
            }));
        }
        entries
    }

    /// Waits for the file system to report something, and takes it in. Says whether anything
    /// indexed changed.
    pub fn wait(&mut self) -> io::Result<bool> {
        let events = self.inotify.read_events()?;
        let before = self.version;
        self.apply(&events);
        Ok(self.version != before)
    }

    fn apply(&mut self, events: &[InotifyEvent]) {
        if events
            .iter()
            .any(|event| event.mask.contains(AddWatchFlags::IN_Q_OVERFLOW))
        {
            // Some were lost, so nothing known can be trusted.
            for (folder, _) in self.places.clone() {
                self.forget(&folder);
                self.refresh(&folder);
            }
            self.version += 1;
            return;
        }
        let mut dirty = BTreeSet::new();
        for event in events {
            let Some(folder) = self.watches.get(&event.wd).cloned() else {
                continue;
            };
            // A folder that arrived or left is read afresh. All are forgotten before any is read,
            // so that one moved from here to there is not forgotten after being found again.
            if event.mask.contains(AddWatchFlags::IN_ISDIR)
                && let Some(name) = &event.name
            {
                self.forget(&folder.join(name));
            }
            dirty.insert(folder);
        }
        for folder in dirty {
            self.refresh(&folder);
        }
    }

    /// Reads one folder again, and any new folder within it.
    fn refresh(&mut self, path: &Path) {
        let depth = self
            .places
            .iter()
            .find_map(|(place, _)| Some(path.strip_prefix(place).ok()?.components().count()));
        let is_folder = fs::symlink_metadata(path).is_ok_and(|found| found.is_dir());
        let (Some(depth), true) = (depth, is_folder) else {
            self.forget(path);
            return;
        };
        let changes = AddWatchFlags::IN_CREATE
            | AddWatchFlags::IN_DELETE
            | AddWatchFlags::IN_MOVED_FROM
            | AddWatchFlags::IN_MOVED_TO
            | AddWatchFlags::IN_CLOSE_WRITE
            | AddWatchFlags::IN_ATTRIB
            | AddWatchFlags::IN_ONLYDIR
            | AddWatchFlags::IN_DONT_FOLLOW;
        // Watched before it is read, so that nothing slips in between.
        let watch = match self.inotify.add_watch(path, changes) {
            Ok(watch) => watch,
            Err(error) => {
                println!("[INDEX] cannot watch {}: {error}", path.display());
                return;
            }
        };
        self.watches.insert(watch, path.to_owned());
        let known = self.folders.get(path).map_or(0, |f| f.children.len());
        let children = read(path, MOST.saturating_sub(self.count - known));
        let below: Vec<PathBuf> = children
            .iter()
            .filter(|child| child.folder && depth < DEEPEST)
            .map(|child| path.join(&child.name))
            .collect();
        self.count = self.count - known + children.len();
        let same = self
            .folders
            .get(path)
            .is_some_and(|f| f.children == children);
        let old = self
            .folders
            .insert(path.to_owned(), Folder { watch, children });
        if !same {
            self.version += 1;
        }
        for gone in old.iter().flat_map(|f| &f.children).filter(|c| c.folder) {
            let gone = path.join(&gone.name);
            if !below.contains(&gone) {
                self.forget(&gone);
            }
        }
        for folder in below {
            if !self.folders.contains_key(&folder) {
                self.refresh(&folder);
            }
        }
    }

    /// Drops a folder and all within it.
    fn forget(&mut self, path: &Path) {
        let gone: Vec<PathBuf> = self
            .folders
            .range(path.to_owned()..)
            .map(|(folder, _)| folder)
            .take_while(|folder| folder.starts_with(path))
            .cloned()
            .collect();
        for folder in gone {
            let Some(found) = self.folders.remove(&folder) else {
                continue;
            };
            self.count -= found.children.len();
            self.version += 1;
            if self.watches.get(&found.watch) == Some(&folder) {
                self.watches.remove(&found.watch);
                // Already gone if the folder was deleted.
                let _ = self.inotify.rm_watch(found.watch);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(index: &Index) -> Vec<String> {
        let mut paths: Vec<_> = index.entries().into_iter().map(|e| e.path).collect();
        paths.sort();
        paths
    }

    #[test]
    fn follows_files_and_folders_as_they_change() {
        let root = std::env::temp_dir().join(format!("rd-index-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("a/deep")).unwrap();
        fs::write(root.join("a/deep/one"), "1").unwrap();
        fs::write(root.join(".hidden"), "").unwrap();
        let mut index = Index::new(&[(root.to_str().unwrap(), "/shared")]).unwrap();
        assert_eq!(
            paths(&index),
            ["/shared/a", "/shared/a/deep", "/shared/a/deep/one"]
        );

        fs::write(root.join("two"), "22").unwrap();
        assert!(index.wait().unwrap());
        assert!(paths(&index).contains(&"/shared/two".to_owned()));

        // A folder moved takes what is in it, and is still watched.
        fs::create_dir(root.join("b")).unwrap();
        assert!(index.wait().unwrap());
        fs::rename(root.join("a/deep"), root.join("b/moved")).unwrap();
        assert!(index.wait().unwrap());
        assert_eq!(
            paths(&index),
            [
                "/shared/a",
                "/shared/b",
                "/shared/b/moved",
                "/shared/b/moved/one",
                "/shared/two"
            ]
        );
        fs::remove_file(root.join("b/moved/one")).unwrap();
        assert!(index.wait().unwrap());
        fs::remove_dir_all(root.join("b")).unwrap();
        while paths(&index) != ["/shared/a", "/shared/two"] {
            index.wait().unwrap();
        }
        fs::remove_dir_all(root).unwrap();
    }
}
