//! Where Files is, what it lists and what it may ask.

use super::*;
use disk::{Item, Root};
use rd_sdk::Picture;
use std::path::PathBuf;
use std::rc::Rc;

/// Something large, or that cannot be compared: equal only to itself.
#[derive(Debug)]
pub(super) struct Same<T>(pub(super) Rc<T>);

impl<T> Same<T> {
    pub(super) fn new(value: T) -> Self {
        Self(Rc::new(value))
    }
}

impl<T> Clone for Same<T> {
    fn clone(&self) -> Self {
        Self(Rc::clone(&self.0))
    }
}

impl<T> PartialEq for Same<T> {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

#[derive(Clone, PartialEq, Default)]
pub(super) enum At {
    #[default]
    Home,
    /// A folder: its place, and the way to it from there.
    Folder(Root, PathBuf),
    Category(Category),
    Favourites,
    Bin,
    Storage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Category {
    Pictures,
    Text,
    Archives,
    Recent,
}

impl Category {
    pub(super) const ALL: [Self; 4] = [Self::Pictures, Self::Text, Self::Archives, Self::Recent];

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Pictures => "Pictures",
            Self::Text => "Text",
            Self::Archives => "Archives",
            Self::Recent => "Recent",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Folder,
    Picture,
    Text,
    Archive,
    Other,
}

impl Kind {
    pub(super) fn of(item: &Item) -> Self {
        if item.folder {
            return Self::Folder;
        }
        match item.extension().as_str() {
            "bmp" | "png" | "jpg" | "jpeg" => Self::Picture,
            "txt" | "md" | "toml" | "conf" | "sh" | "log" => Self::Text,
            "zip" => Self::Archive,
            _ => Self::Other,
        }
    }

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Folder => "Folder",
            Self::Picture => "Picture",
            Self::Text => "Text",
            Self::Archive => "Archive",
            Self::Other => "File",
        }
    }
}

#[derive(Clone, PartialEq)]
pub(super) enum Preview {
    None,
    Picture(Same<Picture>),
    Lines(Rc<Vec<String>>),
}

#[derive(Clone, Copy, PartialEq, Default)]
pub(super) enum Sort {
    #[default]
    Name,
    Size,
    Date,
}

impl Sort {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Size => "size",
            Self::Date => "date",
        }
    }
}

/// What the home screen sums up.
#[derive(Clone, PartialEq, Default)]
pub(super) struct Summary {
    pub(super) places: Vec<(Root, usize)>,
    pub(super) files: usize,
    /// Bytes of pictures, of text, of archives and of everything else.
    pub(super) bytes: [u64; 4],
}

/// What the storage screen shows.
#[derive(Clone, PartialEq, Default)]
pub(super) struct Usage {
    /// What takes the most: folders with all inside them, and files.
    pub(super) biggest: Vec<(Item, u64)>,
    /// Bytes free on each volume, once allowed.
    pub(super) free: Vec<(String, u64)>,
}

/// What was copied or cut, until it is pasted.
#[derive(Clone, PartialEq)]
pub(super) struct Clipboard {
    pub(super) paths: Vec<PathBuf>,
    pub(super) moving: bool,
}

#[derive(Clone, PartialEq)]
pub(super) enum Naming {
    Folder,
    File,
    Rename(PathBuf),
    Archive(Vec<PathBuf>),
}

#[derive(Clone, PartialEq)]
pub(super) enum Sure {
    Delete(Vec<PathBuf>),
    EmptyBin,
}

#[derive(Clone, PartialEq)]
pub(super) enum Dialog {
    Menu(Vec<&'static str>),
    Name(Naming, String),
    Confirm(Sure),
    Details(Vec<(&'static str, String)>),
    Unsaved,
}

pub(super) fn size(bytes: u64) -> String {
    match bytes {
        0..1024 => format!("{bytes} bytes"),
        1024..0x10_0000 => format!("{} KB", bytes >> 10),
        0x10_0000..0x4000_0000 => format!("{:.1} MB", bytes as f64 / f64::from(1 << 20)),
        _ => format!("{:.1} GB", bytes as f64 / f64::from(1 << 30)),
    }
}

pub(super) fn items(count: usize) -> String {
    match count {
        1 => "1 item".into(),
        _ => format!("{count} items"),
    }
}

/// The date `seconds` after 1970, as year, month and day.
pub(super) fn date(seconds: u64) -> String {
    let (year, month, day) = rd_sdk::civil(seconds);
    format!("{year}-{month:02}-{day:02}")
}
