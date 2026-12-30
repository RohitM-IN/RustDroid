//! Files: the shared folder and the SD card, to browse and manage, and the system's own files,
//! to read and copy from.

mod app;
mod content;
mod model;
mod storage;
mod view;

use view::Msg;

use content::{browse, doc, open};
use storage::{disk, jobs};

use disk::{Item, Root, Roots};
use jobs::Job;
use open::{Editor, Opened, Viewer};
use rd_sdk::design::Image;
use rd_sdk::{Canvas, Device, Permission, Picture, Rect, Storage, Thumbnail};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use model::*;

/// Anything larger is listed but not decoded.
const LARGEST: u64 = 8 << 20;
/// A JPEG may be larger, as it is decoded at a fraction of its size.
const LARGEST_JPEG: u64 = 32 << 20;

const FAVOURITES: &str = "favourites";

/// Between looks over every folder while the home screen is up.
const OVERVIEW: Duration = Duration::from_secs(10);

#[derive(Clone, PartialEq, Default)]
struct Files {
    roots: Rc<Roots>,
    at: At,
    items: Rc<Vec<Item>>,
    /// Read as they come into view.
    previews: browse::Previews,
    summary: Summary,
    usage: Usage,
    open: Option<Opened>,
    /// What is chosen, to act on together.
    selected: BTreeSet<PathBuf>,
    selecting: bool,
    clipboard: Option<Clipboard>,
    dialog: Option<Dialog>,
    /// What is searched for, while searching.
    query: Option<String>,
    typing: bool,
    sort: Sort,
    rows: bool,
    favourites: Vec<PathBuf>,
    /// Work under way, and how far it is.
    job: Option<Same<RefCell<Job>>>,
    progress: (u64, u64),
    /// Whether the text being saved is to be left once it is.
    leaving: bool,
    /// What the last action came to.
    note: String,
    /// When every folder was last looked over, which is only done without an index.
    overviewed: Option<Instant>,
    /// Everything shared, as the index service has it, and the version that is.
    index: Option<(u64, Same<Vec<Item>>)>,
    /// Whether the screen is behind the index.
    stale: bool,
    /// Counts the thumbnails that have arrived, so that the screen is drawn with them.
    thumbnails: u32,
}

fn main() {
    rd_sdk::design::run(Files::default())
}
