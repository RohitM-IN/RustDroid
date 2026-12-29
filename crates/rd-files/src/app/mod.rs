//! Files as the system sees it: drawing, fingers and time.

mod actions;
mod touch;

use super::*;
use disk::Root;
use open::Opened;
use rd_sdk::{App, Device, Screen, Typed};
use std::path::{Path, PathBuf};
use std::time::Duration;

impl App for Files {
    fn draw(&self, screen: &mut Screen<'_>) {
        view::draw(self, screen);
    }

    fn start(&mut self, device: &mut Device) {
        let kept = device.storage().read(FAVOURITES).ok().flatten();
        let kept = String::from_utf8(kept.unwrap_or_default()).unwrap_or_default();
        self.favourites = kept.lines().map(PathBuf::from).collect();
        self.consult(device);
        self.reload();
    }

    /// The folder that is open and how far down it: the place among `Root::ALL`, the scroll,
    /// then the way there.
    fn save(&self) -> Option<Vec<u8>> {
        let At::Folder(root, rest) = &self.at else {
            return None;
        };
        let place = Root::ALL.iter().position(|r| r == root)?;
        Some(format!("{place} {} {}", self.scroll, rest.to_str()?).into_bytes())
    }

    fn restore(&mut self, saved: &[u8]) {
        let saved = String::from_utf8_lossy(saved);
        let mut parts = saved.splitn(3, ' ');
        let place = parts.next().and_then(|p| p.parse::<usize>().ok());
        let scroll = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
        let (Some(&root), Some(rest)) = (place.and_then(|p| Root::ALL.get(p)), parts.next()) else {
            return;
        };
        // It may have gone meanwhile.
        if !self.roots.dir(root).join(rest).is_dir() {
            return;
        }
        self.go(At::Folder(root, PathBuf::from(rest)));
        self.scroll = scroll.min(self.most());
        self.load_previews();
    }

    fn tap(&mut self, x: i32, y: i32, device: &mut Device) {
        self.note.clear();
        if let Some(job) = &self.job {
            let tapped = view::job(self).tapped(rd_sdk::area(), x, y);
            if tapped == Some(view::Chosen::Stop) {
                job.0.borrow_mut().cancel();
                self.job = None;
                self.note = "Cancelled".into();
                self.reload();
            }
            return;
        }
        if self.dialog.is_some() {
            self.tap_dialog(x, y, device);
        } else if self.open.is_some() {
            self.tap_open(x, y);
        } else if self.at == At::Home {
            self.tap_home(x, y);
        } else {
            self.tap_list(x, y, device);
        }
        self.load_previews();
    }

    fn hold(&mut self, x: i32, y: i32, _device: &mut Device) -> bool {
        if self.open.is_some() || self.dialog.is_some() || self.job.is_some() {
            return false;
        }
        let Some(item) = self.entry_at(x, y) else {
            return false;
        };
        let path = self.items[item].path.clone();
        self.typing = false;
        self.selecting = true;
        self.selected.insert(path);
        println!("[FILES] selected: {}", self.selected.len());
        true
    }

    fn drag(&mut self, dy: i32) {
        if self.dialog.is_some() || self.job.is_some() {
            return;
        }
        match &mut self.open {
            Some(Opened::Picture(viewer)) => viewer.pan(0, dy),
            Some(Opened::Text(editor)) => editor.scroll_by(-dy),
            Some(_) => {}
            None => {
                let to = i64::from(self.scroll) - i64::from(dy);
                self.scroll = to.clamp(0, i64::from(self.most())) as u32;
            }
        }
    }

    fn drag_across(&mut self, dx: i32) {
        if let Some(Opened::Picture(viewer)) = &mut self.open {
            viewer.pan(dx, 0);
        }
    }

    fn pinches(&self) -> bool {
        self.dialog.is_none() && self.job.is_none() && matches!(self.open, Some(Opened::Picture(_)))
    }

    fn pinch(&mut self, scale: f32, x: i32, y: i32) {
        if let Some(Opened::Picture(viewer)) = &mut self.open {
            viewer.pinch(scale, (x, y));
        }
    }

    fn swiped(&mut self, dx: i32, dy: i32) {
        if let Some(Opened::Picture(viewer)) = &mut self.open
            && dx.abs() > rd_sdk::sized(120) as i32
            && dx.abs() > dy.abs() * 2
        {
            viewer.swiped(if dx < 0 { 1 } else { -1 });
        }
    }

    fn visibility(&mut self, visible: bool, _device: &mut Device) {
        // What was added meanwhile is shown at once.
        if visible {
            self.overviewed = None;
        }
    }

    fn keyboard(&self) -> bool {
        self.typing
    }

    /// A name or search being typed. A whole file is not copied.
    fn copy(&self) -> Option<String> {
        match &self.dialog {
            Some(Dialog::Name(_, name)) => Some(name.clone()),
            Some(_) => None,
            None => self.query.clone(),
        }
    }

    fn multiline(&self) -> bool {
        self.dialog.is_none() && matches!(self.open, Some(Opened::Text(_)))
    }

    fn typed(&mut self, typed: Typed, _device: &mut Device) {
        let text = match &mut self.dialog {
            Some(Dialog::Name(_, name)) => name,
            Some(_) => return,
            None => {
                if let Some(Opened::Text(editor)) = &mut self.open {
                    editor.typed(typed);
                    return;
                }
                match &mut self.query {
                    Some(query) => query,
                    None => return,
                }
            }
        };
        match typed {
            Typed::Char(c) if text.chars().count() < 60 => text.push(c),
            Typed::Char(_) => {}
            Typed::Delete => {
                text.pop();
            }
            Typed::Enter if self.dialog.is_some() => self.confirm(),
            Typed::Enter => self.typing = false,
            // The framework's.
            Typed::Copy | Typed::Paste => {}
        }
        if self.dialog.is_none() && self.query.is_some() {
            self.scroll = 0;
            self.reload();
        }
    }

    /// Leaves whatever was last entered.
    fn back(&mut self) -> bool {
        if self.job.is_some() {
            return true;
        }
        self.note.clear();
        if self.dialog.take().is_some() {
            self.typing = false;
        } else if self.typing && matches!(self.open, Some(Opened::Text(_))) {
            // The keyboard goes first, leaving the text the whole screen.
            self.typing = false;
        } else if matches!(&self.open, Some(Opened::Text(editor)) if editor.unsaved) {
            self.dialog = Some(Dialog::Unsaved);
            self.typing = false;
        } else if self.open.take().is_some() {
            self.typing = false;
            self.reload();
        } else if self.selecting {
            self.selecting = false;
            self.selected.clear();
        } else if self.query.take().is_some() {
            self.typing = false;
            self.reload();
        } else {
            match self.at.clone() {
                At::Home => return false,
                At::Folder(root, rest) if rest.components().next().is_some() => {
                    let above = rest.parent().map(Path::to_owned).unwrap_or_default();
                    self.go(At::Folder(root, above));
                }
                _ => self.go(At::Home),
            }
        }
        println!("[FILES] back");
        true
    }

    fn every(&self) -> Option<Duration> {
        self.job.as_ref().map(|_| Duration::from_millis(1))
    }

    // Others add to the folders while this one is away.
    fn update(&mut self, device: &mut Device) {
        if self.job.is_some() {
            self.work();
            return;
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
        self.load_previews();
    }
}
