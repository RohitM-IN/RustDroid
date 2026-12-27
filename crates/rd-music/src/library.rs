//! The tracks: every sound file in the places applications share.

use std::fs;
use std::path::{Path, PathBuf};

/// Folders within folders looked into.
const DEPTH: usize = 4;
const MOST: usize = 500;
/// The names of the files the audio service can play.
const KINDS: [&str; 17] = [
    "aac", "aif", "aiff", "caf", "flac", "m4a", "m4b", "mka", "mp1", "mp2", "mp3", "mp4", "oga",
    "ogg", "opus", "wav", "webm",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Track {
    pub path: PathBuf,
    pub title: String,
    /// The folder it is in.
    pub folder: String,
    /// What its name says it is, such as `MP3`.
    pub kind: String,
    /// 0 until the audio service has said, or if it cannot.
    pub ms: u64,
}

/// A folder with tracks directly in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folder {
    pub path: PathBuf,
    pub name: String,
    pub count: usize,
}

/// A file name as it is to be shown: without the marks that take no room and have no shape.
fn shown(part: Option<&std::ffi::OsStr>) -> String {
    let text = part.map_or_else(String::new, |p| p.to_string_lossy().into_owned());
    let hidden = |c: char| c.is_control() || matches!(c, '\u{200b}'..='\u{200f}' | '\u{feff}');
    text.chars()
        .filter(|c| !hidden(*c))
        .collect::<String>()
        .trim()
        .to_owned()
}

/// The track at `path`, if its name says it is sound.
fn track(path: PathBuf) -> Option<Track> {
    let extension = path.extension()?.to_str()?;
    if !KINDS.iter().any(|k| extension.eq_ignore_ascii_case(k)) {
        return None;
    }
    Some(Track {
        title: shown(path.file_stem()),
        folder: shown(path.parent()?.file_name()),
        kind: extension.to_ascii_uppercase(),
        ms: 0,
        path,
    })
}

fn walk(directory: &Path, depth: usize, found: &mut Vec<Track>) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        // Hidden ones include the recycle bin.
        if found.len() >= MOST || name.to_string_lossy().starts_with('.') {
            continue;
        }
        // Links are not followed.
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() && depth < DEPTH {
            walk(&path, depth + 1, found);
        } else if kind.is_file() {
            found.extend(track(path));
        }
    }
}

fn by_title(mut tracks: Vec<Track>) -> Vec<Track> {
    tracks.sort_by_key(|t| (t.title.to_lowercase(), t.path.clone()));
    tracks
}

/// The tracks under the `roots`, by title.
pub fn tracks(roots: &[&str]) -> Vec<Track> {
    let mut found = Vec::new();
    for root in roots {
        walk(Path::new(root), 0, &mut found);
    }
    by_title(found)
}

/// The tracks among the indexed `files`, each given as whether it is a folder and its path.
pub fn indexed(files: impl Iterator<Item = (bool, String)>) -> Vec<Track> {
    let found = files
        .filter(|(folder, _)| !folder)
        .map(|(_, path)| PathBuf::from(path))
        // The root and the place count as two.
        .filter(|path| path.components().count() <= DEPTH + 3)
        .filter_map(track)
        .take(MOST);
    by_title(found.collect())
}

/// The folders the `tracks` are in, by name.
pub fn folders(tracks: &[Track]) -> Vec<Folder> {
    let mut found: Vec<Folder> = Vec::new();
    for track in tracks {
        let Some(path) = track.path.parent() else {
            continue;
        };
        match found.iter_mut().find(|f| f.path == path) {
            Some(folder) => folder.count += 1,
            None => found.push(Folder {
                path: path.to_owned(),
                name: track.folder.clone(),
                count: 1,
            }),
        }
    }
    found.sort_by_key(|f| (f.name.to_lowercase(), f.path.clone()));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_visible_sound_files_are_listed_by_title_and_folder() {
        let root = std::env::temp_dir().join(format!("rd-music-{}", std::process::id()));
        for file in [
            "b\u{200b}.wav",
            "deep/A.MP3",
            "deep/c.flac",
            ".trash/c.wav",
            "notes.txt",
        ] {
            let path = root.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, b"").unwrap();
        }
        let found = tracks(&[root.to_str().unwrap(), "/nowhere"]);
        let titles: Vec<_> = found.iter().map(|t| t.title.as_str()).collect();
        assert_eq!(titles, ["A", "b", "c"]);
        assert_eq!(
            (found[0].folder.as_str(), found[0].kind.as_str()),
            ("deep", "MP3")
        );
        let folders = folders(&found);
        let deep = folders.iter().find(|f| f.name == "deep").unwrap();
        assert_eq!((folders.len(), deep.count), (2, 2));
        fs::remove_dir_all(root).unwrap();
    }
}
