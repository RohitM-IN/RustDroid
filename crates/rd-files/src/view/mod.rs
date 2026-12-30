//! How Files looks: each screen as a page of the design system.

mod home;
mod list;
mod opened;
mod overlay;
mod storage;
mod title;

use crate::{At, Files, Kind};
use rd_sdk::design::{Gesture, Page, Point};
use rd_sdk::{Typed, sized};

pub const WHITE: u32 = 0xFF_FFFF;

/// The height of a line of the editor's text.
pub fn line_height() -> u32 {
    sized(44)
}

/// What can be chosen or done on any screen.
#[derive(Clone)]
pub enum Msg {
    Back,
    Go(At),
    Place(crate::disk::Root),
    /// A part of the path, `None` being home.
    Crumb(Option<usize>),
    /// An entry of the list, by its place in it.
    Entry(usize),
    Hold(usize),
    Search,
    Query(String),
    /// Enter, in the search field.
    Searched,
    More,
    SelectAll,
    /// One of the actions of the bottom bar.
    Act(&'static str),
    /// A place in the menu.
    Choose(usize),
    Yes,
    No,
    /// Leaves a question without answering it.
    Dismiss,
    Name(String),
    StopJob,
    FreeSpace,
    /// One of what takes the most room.
    Big(usize),
    Gesture(Gesture),
    /// Closer, or further.
    Zoom(bool),
    Discard,
    Extract,
    Details,
    Text(Typed),
    TextTap(Point),
    TextDrag(i32),
    Done,
    Save,
    Ignore,
}

/// The colour that goes with a kind of file.
pub(super) fn kind_colour(kind: Kind) -> u32 {
    match kind {
        Kind::Folder => 0xF0_A030,
        Kind::Picture => 0xD9_467A,
        Kind::Text => 0x2F_7DD1,
        Kind::Archive => 0x8B_5CF6,
        Kind::Other => 0x6B_7285,
    }
}

pub fn screen(files: &Files) -> Page<Msg> {
    let page = match &files.open {
        Some(open) => opened::page(files, open),
        None if files.at == At::Home => home::page(files),
        None if files.at == At::Storage => storage::page(files),
        None => list::page(files),
    };
    let page = if files.can_go_back() {
        page.back(Msg::Back)
    } else {
        page
    };
    let page = page.toast(files.note.as_str());
    page.dialog(overlay::dialog(files))
}
