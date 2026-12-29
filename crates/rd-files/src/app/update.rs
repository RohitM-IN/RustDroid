//! What each message does.

use crate::view::Msg;
use crate::*;
use rd_sdk::Typed;
use rd_sdk::design::Gesture;

/// The longest name or search typed.
const LONGEST: usize = 60;

/// A key into a name or a search. Enter is seen to by who asks.
fn write(text: &mut String, typed: Typed) {
    match typed {
        Typed::Char(c) if text.chars().count() < LONGEST => text.push(c),
        Typed::Delete => {
            text.pop();
        }
        _ => {}
    }
}

impl Files {
    pub(crate) fn act_on(&mut self, message: Msg, device: &mut Device) {
        // While a job runs, only stopping it does anything.
        if let Some(job) = &self.job {
            if matches!(message, Msg::StopJob) {
                job.0.borrow_mut().cancel();
                self.job = None;
                self.note = "Cancelled".into();
                self.reload();
            }
            return;
        }
        self.note.clear();
        match message {
            Msg::Back => self.back(),
            Msg::Go(at) => self.go(at),
            Msg::Place(root) => {
                println!("[FILES] place: {}", root.name());
                self.go(At::Folder(root, PathBuf::new()));
            }
            Msg::Crumb(depth) => self.go_to(depth),
            Msg::Entry(at) => self.tapped(at),
            Msg::Hold(at) => self.held(at),
            Msg::Search => {
                self.typing = self.query.is_none();
                self.query = self.query.is_none().then(String::new);
                self.reload();
            }
            Msg::Query(typed) => {
                if typed == Typed::Enter {
                    self.typing = false;
                } else if let Some(query) = &mut self.query {
                    write(query, typed);
                    self.reload();
                }
            }
            Msg::More => {
                self.typing = false;
                self.dialog = Some(Dialog::Menu(self.menu()));
            }
            Msg::SelectAll => {
                self.selected = self.items.iter().map(|item| item.path.clone()).collect();
            }
            Msg::Act(action) => {
                self.act(action);
                if self.dialog.is_none() && self.job.is_none() {
                    self.reload();
                }
            }
            Msg::Choose(at) => {
                if let Some(Dialog::Menu(options)) = self.dialog.take()
                    && let Some(&option) = options.get(at)
                {
                    self.choose(option, device);
                    self.reload();
                }
            }
            Msg::Yes => self.confirm(),
            Msg::No => {
                // Not saving is leaving.
                if self.dialog.take() == Some(Dialog::Unsaved) {
                    self.open = None;
                    self.reload();
                }
                self.typing = false;
            }
            Msg::Dismiss => {
                self.dialog = None;
                self.typing = false;
            }
            Msg::Name(typed) => {
                if typed == Typed::Enter {
                    self.confirm();
                } else if let Some(Dialog::Name(_, name)) = &mut self.dialog {
                    write(name, typed);
                }
            }
            Msg::FreeSpace => {
                device.ask(Permission::StorageInfo);
                self.usage.free = device.volumes().unwrap_or_default();
            }
            Msg::Big(at) => self.open_big(at),
            Msg::Gesture(gesture) => self.gesture(gesture),
            Msg::Zoom(closer) => {
                if let Some(Opened::Picture(viewer)) = &mut self.open {
                    viewer.zoom_by(closer);
                }
            }
            Msg::Discard => self.discard_shown(),
            Msg::Extract => self.extract(),
            Msg::Details => {
                if let Some(Opened::Other(item)) = &self.open {
                    let path = item.path.clone();
                    self.details(&[path]);
                }
            }
            Msg::Text(typed) => {
                if let Some(Opened::Text(editor)) = &mut self.open {
                    editor.typed(typed);
                }
            }
            Msg::TextTap(point) => self.text_tapped(point),
            Msg::TextDrag(dy) => {
                if let Some(Opened::Text(editor)) = &mut self.open {
                    editor.scroll_by(-dy);
                }
            }
            Msg::Done => self.typing = false,
            Msg::Save => {
                if let Some(Opened::Text(editor)) = &self.open {
                    let job = editor.save();
                    self.typing = false;
                    self.begin(job);
                }
            }
            Msg::StopJob | Msg::Ignore => {}
        }
    }

    /// Whether there is anything to leave.
    pub(crate) fn can_go_back(&self) -> bool {
        self.open.is_some() || self.selecting || self.query.is_some() || self.at != At::Home
    }

    /// Leaves whatever was last entered.
    fn back(&mut self) {
        if self.typing && matches!(self.open, Some(Opened::Text(_))) {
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
                At::Home => {}
                At::Folder(root, rest) if rest.components().next().is_some() => {
                    let above = rest.parent().map(Path::to_owned).unwrap_or_default();
                    self.go(At::Folder(root, above));
                }
                _ => self.go(At::Home),
            }
        }
        println!("[FILES] back");
    }

    fn tapped(&mut self, at: usize) {
        let Some(item) = self.items.get(at).cloned() else {
            return;
        };
        if self.selecting {
            if !self.selected.remove(&item.path) {
                self.selected.insert(item.path);
            }
        } else if self.at == At::Bin {
            self.selecting = true;
            self.selected.insert(item.path);
        } else if item.folder {
            if let Some((root, rest)) = self.roots.locate(&item.path) {
                println!("[FILES] folder {}", item.name);
                self.go(At::Folder(root, rest));
            }
        } else {
            self.open_item(&item);
        }
    }

    fn held(&mut self, at: usize) {
        let Some(item) = self.items.get(at) else {
            return;
        };
        let path = item.path.clone();
        self.typing = false;
        self.selecting = true;
        self.selected.insert(path);
        println!("[FILES] selected: {}", self.selected.len());
    }

    /// One of what takes the most room.
    fn open_big(&mut self, at: usize) {
        let Some((item, _)) = self.usage.biggest.get(at).cloned() else {
            return;
        };
        match self.roots.locate(&item.path) {
            Some((root, rest)) if item.folder => self.go(At::Folder(root, rest)),
            _ => self.open_item(&item),
        }
    }

    fn gesture(&mut self, gesture: Gesture) {
        let Some(Opened::Picture(viewer)) = &mut self.open else {
            return;
        };
        match gesture {
            Gesture::Pinch(scale, x, y) => viewer.pinch(scale, (x, y)),
            Gesture::Pan(dx, dy) => viewer.pan(dx, dy),
            Gesture::Swipe(by) => viewer.swiped(by),
        }
    }

    /// Puts the picture being looked at in the bin.
    fn discard_shown(&mut self) {
        let Some(Opened::Picture(viewer)) = &self.open else {
            return;
        };
        let path = viewer.path();
        if !self.writable(&path) {
            return;
        }
        match disk::discard(&self.roots, &path) {
            Ok(()) => {
                self.open = None;
                self.note = "Moved to the recycle bin".into();
                self.reload();
            }
            Err(error) => self.failed(&error),
        }
    }

    fn extract(&mut self) {
        let Some(Opened::Archive(path, _)) = &self.open else {
            return;
        };
        if !self.writable(path) {
            return;
        }
        let path = path.clone();
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        let folder = disk::free(path.parent().unwrap_or(&path), &stem);
        self.open = None;
        self.begin(Job::unpack(&path, &folder));
    }

    /// A tap on the text: near its right edge goes there, elsewhere places the cursor.
    fn text_tapped(&mut self, point: rd_sdk::design::Point) {
        let Some(Opened::Text(editor)) = &mut self.open else {
            return;
        };
        if point.x >= point.width as i32 - rd_sdk::sized(48) as i32 {
            editor.jump(point.y.max(0) as u32, point.height);
        } else if editor.writable {
            editor.place_cursor(point.x, point.y);
            self.typing = true;
        }
    }
}
