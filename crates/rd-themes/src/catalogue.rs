//! Where themes and icon packs come from: the system, what was downloaded or imported,
//! installed packages, and files waiting to be imported. The file format is `rd_ui::look`.

use rd_ui::icons::Pack;
use rd_ui::look::{self, ENDING, LOOK_LIMIT, Look};
use rd_ui::theme::Theme;
use std::fs;
use std::path::{Path, PathBuf};

/// The most files taken from any one place.
pub const MOST: usize = 64;

/// Where something is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// Part of the system.
    Built,
    /// Downloaded or imported to this device.
    Saved,
    /// Carried by an installed package, which is removed to remove it.
    Package(String),
    /// Only in the store so far.
    Store,
}

/// A file read and found fit.
#[derive(Debug, Clone, PartialEq)]
pub struct File {
    pub id: String,
    pub source: Source,
    /// As it was read, to be saved as it is.
    pub text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub author: String,
    pub about: String,
    pub look: Theme,
    pub source: Source,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Icons {
    pub pack: Pack,
    pub source: Source,
}

/// A file found on shared storage, and why it cannot be had if it cannot.
#[derive(Debug, Clone, PartialEq)]
pub struct Waiting {
    pub id: String,
    pub path: PathBuf,
    pub checked: Result<File, String>,
}

/// The themes that are part of the system, the default first.
const BUILT: [(&str, &str); 4] = [
    ("midnight", include_str!("../themes/midnight.rdtheme")),
    ("daylight", include_str!("../themes/daylight.rdtheme")),
    ("neon", include_str!("../themes/neon.rdtheme")),
    ("paper", include_str!("../themes/paper.rdtheme")),
];

/// The `.rdtheme` files of a folder, by name.
fn files(folder: &Path) -> Vec<(String, PathBuf)> {
    let mut found: Vec<_> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.extension().is_some_and(|e| e == ENDING))
        .filter_map(|path| Some((path.file_stem()?.to_str()?.to_owned(), path)))
        .collect();
    found.sort();
    found.truncate(MOST);
    found
}

fn read(path: &Path) -> Result<String, String> {
    fs::metadata(path)
        .ok()
        .filter(|m| m.is_file() && m.len() <= LOOK_LIMIT as u64)
        .and_then(|_| fs::read_to_string(path).ok())
        .ok_or_else(|| "it cannot be read, or is too large".to_owned())
}

/// Every file on this device: the system's, the `saved` folder's, then those in the assets of
/// packages installed under `apps`. One that cannot be used is left out and said.
pub fn installed(saved: &Path, apps: &Path) -> Vec<File> {
    let mut found: Vec<File> = BUILT
        .iter()
        .map(|&(id, text)| File {
            id: id.to_owned(),
            source: Source::Built,
            text: text.to_owned(),
        })
        .collect();
    let mut places = vec![(saved.to_path_buf(), Source::Saved)];
    let mut packages: Vec<_> = fs::read_dir(apps)
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter(|id| !id.starts_with('.'))
        .collect();
    packages.sort();
    places.extend(
        packages
            .into_iter()
            .map(|id| (apps.join(&id).join("assets"), Source::Package(id))),
    );
    for (folder, source) in places {
        for (id, path) in files(&folder) {
            if found.iter().any(|file| file.id == id) {
                continue;
            }
            match read(&path).and_then(|text| look::parse(&id, &text).map(|_| text)) {
                Ok(text) => found.push(File {
                    id,
                    source: source.clone(),
                    text,
                }),
                Err(why) => println!("[THEMES] left out {id}: {why}"),
            }
        }
    }
    found
}

/// What could be imported from the `folders`, leaving out what is already `held`.
pub fn waiting(folders: &[&Path], held: &[File]) -> Vec<Waiting> {
    let mut found: Vec<Waiting> = Vec::new();
    for (id, path) in folders.iter().flat_map(|folder| files(folder)) {
        let checked = read(&path).and_then(|text| {
            look::parse(&id, &text).map(|_| File {
                id: id.clone(),
                source: Source::Saved,
                text,
            })
        });
        let had = held.iter().any(|file| file.id == id);
        if !had && !found.iter().any(|w| w.id == id) {
            found.push(Waiting { id, path, checked });
        }
    }
    found
}

/// The themes and icon packs in `files`, the packs made ready to draw with.
pub fn shelve(files: &[File]) -> (Vec<Entry>, Vec<Icons>) {
    let looks: Vec<(&File, Look)> = files
        .iter()
        .filter_map(|file| Some((file, look::parse(&file.id, &file.text).ok()?)))
        .collect();
    // Packs first: a theme may name one from another file.
    let mut icons: Vec<Icons> = Pack::BUILT
        .iter()
        .map(|&pack| Icons {
            pack,
            source: Source::Built,
        })
        .collect();
    for (file, look) in &looks {
        if !look.has_icons() {
            continue;
        }
        match Pack::add(&file.id, &file.text) {
            Ok(pack) => icons.push(Icons {
                pack,
                source: file.source.clone(),
            }),
            Err(why) => println!("[THEMES] left out the icons of {}: {why}", file.id),
        }
    }
    let mut themes = Vec::new();
    for (file, look) in looks {
        match look.theme() {
            Some(Ok(theme)) => themes.push(Entry {
                id: file.id.clone(),
                name: look.name,
                author: look.author,
                about: look.about,
                look: theme,
                source: file.source.clone(),
            }),
            Some(Err(why)) => println!("[THEMES] left out {}: {why}", file.id),
            None => {}
        }
    }
    (themes, icons)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rd_ui::theme::DARK;

    fn all_in(folder: &str) -> Vec<File> {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join(folder);
        self::files(&folder)
            .into_iter()
            .map(|(id, path)| File {
                id,
                source: Source::Store,
                text: fs::read_to_string(path).unwrap(),
            })
            .collect()
    }

    #[test]
    fn every_file_that_ships_is_accepted() {
        let built = installed(Path::new("/nowhere"), Path::new("/nowhere"));
        for file in built.iter().chain(&all_in("../../themes/store")) {
            let read = look::parse(&file.id, &file.text);
            assert!(read.is_ok(), "{}: {read:?}", file.id);
        }
        let (themes, _) = shelve(&built);
        assert_eq!(themes.len(), BUILT.len());
        assert_eq!(themes[0].look, DARK);
    }

    #[test]
    fn a_theme_finds_the_icons_another_file_brings() {
        let store = all_in("../../themes/store");
        let (themes, icons) = shelve(&store);
        assert!(icons.iter().any(|i| i.pack.name() == "sticker"));
        let candy = themes.iter().find(|t| t.id == "bubblegum").unwrap();
        assert_eq!(candy.look.pack.name(), "sticker");
    }
}
