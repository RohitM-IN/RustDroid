//! The songs and folders, and the small player under them.

use super::{by, span};
use crate::art;
use crate::library::{Folder, Track};
use crate::player::{Aside, Covers, Message, Music};
use rd_sdk::design::{Art, Icon, Image, Item, Page, Tone, item};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

fn songs(count: usize) -> String {
    match count {
        1 => "1 song".to_owned(),
        count => format!("{count} songs"),
    }
}

/// A letter on the colour of a name, for what has no picture.
fn lettered(name: &str) -> Art {
    let letter = name.chars().next().map_or_else(String::new, |first| {
        first.to_uppercase().collect::<String>()
    });
    Art::Tag(letter, art::colours(name).0)
}

fn folder_row(folder: &Folder) -> Item<Message> {
    item(folder.name.clone())
        .detail(songs(folder.count))
        .art(Art::Folder(art::colours(&folder.name).0))
        .tap(Message::Folder(folder.path.clone()))
}

/// The row of the track at `at`, noting that its cover is wanted if it has not been fetched.
fn track_row(
    track: &Track,
    at: usize,
    playing: bool,
    covers: &Covers,
    wanted: &Aside<Rc<RefCell<Vec<PathBuf>>>>,
) -> Item<Message> {
    let own = covers.get(&track.path);
    if own.is_none() {
        let mut wanted = wanted.0.borrow_mut();
        if !wanted.contains(&track.path) {
            wanted.push(track.path.clone());
        }
    }
    let picture = own.cloned().flatten();
    let art = picture.map_or_else(
        || lettered(&track.title),
        |picture| Art::Image(Image::from(picture)),
    );
    let mut about = format!("{}  ·  {}", by(track), track.kind);
    if track.ms > 0 {
        about = format!("{about}  ·  {}", span(track.ms));
    }
    item(track.title.clone())
        .detail(about)
        .art(art)
        .marked(playing)
        .tap(Message::Track(at))
}

impl Music {
    pub(super) fn list_page(&self) -> Page<Message> {
        let inside = self.inside.as_ref().map(|folder| {
            let name = folder
                .file_name()
                .map_or_else(Default::default, |n| n.to_string_lossy());
            (name.into_owned(), folder.display().to_string())
        });
        let (title, key) = match &inside {
            Some((name, path)) => (name.as_str(), path.as_str()),
            None if self.by_folder => ("Music", "folders"),
            None => ("Music", "songs"),
        };
        let places = [
            (Icon::Music, "Songs", Message::ByFolder(false)),
            (Icon::Folder, "Folders", Message::ByFolder(true)),
        ];
        let mut page = Page::new(title)
            .key(key)
            .nav_symbols::<2>(usize::from(self.by_folder), places);
        if inside.is_some() {
            page = page.back(Message::Up);
        }
        if self.tracks.is_empty() {
            return page.empty("No music yet", "Put music on the SD card");
        }
        if self.has_player() {
            page = page.dock(self.small_player());
        }
        let shuffle = |page: Page<Message>, count: String| {
            page.header(count)
                .button("Shuffle all", Message::ShuffleAll, Tone::Usual)
        };
        if let Some(folders) = self.folders() {
            let count = match folders.len() {
                1 => "1 folder".to_owned(),
                count => format!("{count} folders"),
            };
            return shuffle(page, count)
                .list(folders.len(), true, move |row| folder_row(&folders[row]));
        }
        let listed = self.listed();
        let playing = self.current.filter(|_| self.has_player());
        let tracks = self.tracks.clone();
        let (covers, wanted) = (self.covers.clone(), self.wanted.clone());
        shuffle(page, songs(listed.len())).list(listed.len(), true, move |row| {
            let at = listed[row];
            track_row(&tracks[at], at, playing == Some(at), &covers, &wanted)
        })
    }
}
