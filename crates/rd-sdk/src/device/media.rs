//! The media library: the shared pictures and sounds, as the media service has read them. For
//! applications whose manifest asks for the shared folders.

use super::kept::Kept;
use crate::{Device, Media, MediaKind, Picture, Thumbnail};
use rd_interfaces::media::{self, List, Small, Thumbnail as Asked, Watch};
use rustix::fs::{MemfdFlags, memfd_create};
use std::cell::RefCell;
use std::fs::File;
use std::io::{Read, Seek};
use std::os::fd::AsFd;

thread_local! {
    static KEPT: Kept = const { Kept::new(media::NAME) };
    static WATCH: RefCell<rd_service::Watch<Watch>> = const { RefCell::new(rd_service::Watch::new()) };
}

impl Device {
    /// Differs whenever the library has changed: a file come or gone, or its details read. The
    /// service says so unasked, so this is free to call. `None` if there is no library.
    pub fn media_version(&mut self) -> Option<u64> {
        WATCH.with_borrow_mut(rd_service::Watch::version)
    }

    /// Every shared picture or sound by path, and the version they are of.
    pub fn media(&mut self, kind: MediaKind) -> Option<(u64, Vec<Media>)> {
        // Begun again if something changes part way.
        'whole: for _ in 0..3 {
            let mut items = Vec::new();
            let (mut from, mut version) = (0, None);
            loop {
                let page = KEPT
                    .with(|kept| kept.call::<List>(&(kind, from), &[]))
                    .ok()?;
                if *version.get_or_insert(page.version) != page.version {
                    continue 'whole;
                }
                items.extend(page.items);
                match page.next {
                    Some(next) => from = next,
                    None => return Some((page.version, items)),
                }
            }
        }
        None
    }

    /// A small picture of the shared file at `path`, at most 256 pixels a side: a picture made
    /// smaller, or a sound's cover art. Made the first time it is asked for, so keep what is
    /// shown often.
    pub fn thumbnail(&mut self, path: &str) -> Thumbnail {
        asked(path).unwrap_or(Thumbnail::Unknown)
    }
}

/// `None` if the service could not be asked or what it wrote cannot be read.
fn asked(path: &str) -> Option<Thumbnail> {
    let mut file = File::from(memfd_create("thumbnail", MemfdFlags::CLOEXEC).ok()?);
    let small = KEPT
        .with(|kept| kept.call::<Asked>(&path.to_owned(), &[file.as_fd()]))
        .ok()?;
    match small {
        Small::Written => {}
        Small::None => return Some(Thumbnail::None),
        Small::Unknown => return Some(Thumbnail::Unknown),
    }
    let mut bytes = Vec::new();
    file.rewind().ok()?;
    file.read_to_end(&mut bytes).ok()?;
    Picture::decode(&bytes).map(Thumbnail::Made)
}
