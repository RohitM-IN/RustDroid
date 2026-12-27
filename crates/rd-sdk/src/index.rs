//! The files applications share, as the index service knows them. For applications whose
//! manifest asks for those folders.

use crate::kept::Kept;
use crate::{Device, Indexed};
use rd_interfaces::index::{self, List, Watch};
use std::cell::RefCell;

thread_local! {
    static KEPT: Kept = const { Kept::new(index::NAME) };
    static WATCH: RefCell<rd_service::Watch<Watch>> = const { RefCell::new(rd_service::Watch::new()) };
}

impl Device {
    /// Differs whenever a shared file has been added, changed or removed. The index says so
    /// unasked, so this is free to call.
    /// `None` if there is no index, and the folders must be read instead.
    pub fn files_version(&mut self) -> Option<u64> {
        WATCH.with_borrow_mut(rd_service::Watch::version)
    }

    /// Every shared file and folder, with the version they are of.
    pub fn files(&mut self) -> Option<(u64, Vec<Indexed>)> {
        // Begun again if something changes part way.
        'whole: for _ in 0..3 {
            let mut entries = Vec::new();
            let (mut from, mut version) = (0, None);
            loop {
                let page = KEPT.with(|kept| kept.call::<List>(&from, &[])).ok()?;
                if *version.get_or_insert(page.version) != page.version {
                    continue 'whole;
                }
                entries.extend(page.entries);
                match page.next {
                    Some(next) => from = next,
                    None => return Some((page.version, entries)),
                }
            }
        }
        None
    }
}
