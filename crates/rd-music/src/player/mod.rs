//! What Music does: its state, and what each choice changes.

use crate::library::Track;
use rd_sdk::{Picture, Playback};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

mod app;
mod controls;

/// Between the fetching of one cover or length and the next.
const FRAME: Duration = Duration::from_millis(16);

/// How often the service is asked where the song has got to.
const LOOK: Duration = Duration::from_millis(250);

/// The most cover art kept, at a quarter of a megabyte each.
const MOST_COVERS: usize = 32;

/// A finger that has dragged the cover this far down leaves the page of the song playing.
const PULL: u32 = 260;

/// And this far across moves to the next song, or the one before.
const ACROSS: u32 = 140;
/// How many songs are queued with the system to go before the one playing, and after it.
const QUEUED_BEFORE: usize = 8;
const QUEUED_AFTER: usize = 24;

/// The cover art asked for, by where the track is: `None` for one that has none.
pub type Covers = Rc<HashMap<PathBuf, Option<Rc<Picture>>>>;

/// What can be chosen on the screen.
#[derive(Clone, Debug, PartialEq)]
pub enum Message {
    /// All the songs, or by folder.
    ByFolder(bool),
    Folder(PathBuf),
    /// Leaves an opened folder.
    Up,
    /// A track of the list, by its place among all of them.
    Track(usize),
    ShuffleAll,
    /// Opens and closes the page of the song playing.
    Open,
    Close,
    Toggle,
    Previous,
    Next,
    Shuffle,
    Repeat,
    /// The slider of the song held so far along, out of 1000, and then let go.
    Seek(u32),
    Seeked,
    /// A finger dragged over the cover, this far right and down.
    Swipe(i32, i32),
}

/// Kept beside the state but no part of it: what differs here is not worth a new picture.
#[derive(Clone, Default)]
pub struct Aside<T>(pub T);

impl<T> PartialEq for Aside<T> {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

#[derive(Clone, PartialEq, Default)]
pub struct Music {
    pub tracks: Rc<Vec<Track>>,
    /// The track last asked for.
    pub current: Option<usize>,
    /// The list it was chosen from, which the next and previous go through.
    queue: Vec<usize>,
    /// Folders are listed, rather than all the songs.
    pub by_folder: bool,
    /// The folder that has been opened.
    pub inside: Option<PathBuf>,
    /// How many tracks have had their length asked for, without a media library to say.
    probed: usize,
    pub covers: Covers,
    /// The tracks shown that have no cover fetched, which the rows note as they are made.
    pub wanted: Aside<Rc<RefCell<Vec<PathBuf>>>>,
    /// The version of the media library the tracks are from.
    version: Option<u64>,
    pub heard: Playback,
    /// The last track asked for could not be played.
    pub refused: bool,
    /// The page of the song playing is showing.
    pub open: bool,
    /// Where along the song a finger holds the slider.
    pub seeking: Option<u32>,
    /// When the service was last asked.
    looked: Aside<Option<Instant>>,
    pub shuffle: bool,
    pub repeat: bool,
    random: u64,
}
