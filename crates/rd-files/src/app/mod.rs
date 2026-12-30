//! Files as the system sees it: what each message does, and time.

mod actions;
mod update;

use super::*;
use disk::Root;
use rd_sdk::Device;
use rd_sdk::design::{App, Page};
use std::path::PathBuf;
use std::time::Duration;

impl App for Files {
    type Msg = Msg;

    fn page(&self) -> Page<Msg> {
        view::screen(self)
    }

    fn update(&mut self, message: Msg, device: &mut Device) {
        self.act_on(message, device);
    }

    fn start(&mut self, device: &mut Device) {
        let kept = device.storage().read(FAVOURITES).ok().flatten();
        let kept = String::from_utf8(kept.unwrap_or_default()).unwrap_or_default();
        self.favourites = kept.lines().map(PathBuf::from).collect();
        self.consult(device);
        self.reload();
    }

    /// The folder that is open: its place among `Root::ALL`, then the way there.
    fn save(&self) -> Option<Vec<u8>> {
        let At::Folder(root, rest) = &self.at else {
            return None;
        };
        let place = Root::ALL.iter().position(|r| r == root)?;
        Some(format!("{place} {}", rest.to_str()?).into_bytes())
    }

    fn restore(&mut self, saved: &[u8]) {
        let saved = String::from_utf8_lossy(saved);
        let Some((place, rest)) = saved.split_once(' ') else {
            return;
        };
        let Some(&root) = place.parse::<usize>().ok().and_then(|p| Root::ALL.get(p)) else {
            return;
        };
        // It may have gone meanwhile.
        if self.roots.dir(root).join(rest).is_dir() {
            self.go(At::Folder(root, PathBuf::from(rest)));
        }
    }

    fn visibility(&mut self, visible: bool, _device: &mut Device) {
        // What was added meanwhile is shown at once.
        if visible {
            self.overviewed = None;
        }
    }

    fn every(&self) -> Option<Duration> {
        // Quickly while there is work, or a thumbnail on the way.
        (self.job.is_some() || self.previews.waiting()).then(|| Duration::from_millis(1))
    }

    // Others add to the folders while this one is away.
    fn tick(&mut self, device: &mut Device) {
        if self.job.is_some() {
            self.work();
            return;
        }
        if self.previews.fetch(device) {
            self.thumbnails = self.thumbnails.wrapping_add(1);
        }
        self.consult(device);
        let still = self.open.is_none() && self.dialog.is_none() && self.query.is_none();
        // Without an index there is no knowing what changed, so the folders are read again: one
        // often, all of them seldom. The system's files never change.
        let unknown = self.index.is_none()
            && match self.at {
                At::Folder(root, _) => !root.read_only(),
                At::Home => self.overviewed.is_none_or(|at| at.elapsed() >= OVERVIEW),
                _ => false,
            };
        if still && (self.stale || unknown) {
            self.reload();
        }
    }
}
