//! Where a tap landed, and what that means on each screen.

use super::*;

impl Files {
    pub(super) fn tap_home(&mut self, x: i32, y: i32) {
        if view::HERO.contains(x, y) {
            self.go(At::Storage);
        } else if let Some(at) = (0..4).find(|&at| view::chip(at).contains(x, y)) {
            self.go(At::Category(Category::ALL[at]));
        } else if view::FAVOURITES_TILE.contains(x, y) {
            self.go(At::Favourites);
        } else if view::BIN_TILE.contains(x, y) {
            self.go(At::Bin);
        } else if let Some(root) = Root::ALL
            .into_iter()
            .find(|&root| self.roots.has(root) && self.place_area(root).contains(x, y))
        {
            println!("[FILES] place: {}", root.name());
            self.go(At::Folder(root, PathBuf::new()));
        }
    }

    pub(super) fn tap_dialog(&mut self, x: i32, y: i32, device: &mut Device) {
        match self.dialog.clone() {
            Some(Dialog::Menu(options)) => {
                let option =
                    (0..options.len()).find(|&at| view::option(options.len(), at).contains(x, y));
                self.dialog = None;
                if let Some(at) = option {
                    self.choose(options[at], device);
                    self.reload();
                }
            }
            Some(Dialog::Details(_)) => self.dialog = None,
            Some(dialog) => {
                let [cancel, done] = view::buttons(view::sheet(&dialog));
                if done.contains(x, y) {
                    self.confirm();
                } else if cancel.contains(x, y) {
                    self.dialog = None;
                    self.typing = false;
                    // Not saving is leaving.
                    if dialog == Dialog::Unsaved {
                        self.open = None;
                    }
                }
            }
            None => {}
        }
    }

    pub(super) fn tap_open(&mut self, x: i32, y: i32) {
        let writable = |path: &Path| self.writable(path);
        match &self.open {
            Some(Opened::Picture(viewer)) => {
                let path = viewer.path();
                let delete = writable(&path) && view::VIEW_DELETE.contains(x, y);
                let Some(Opened::Picture(viewer)) = &mut self.open else {
                    return;
                };
                if view::ZOOM_OUT.contains(x, y) {
                    viewer.zoom_by(false);
                } else if view::ZOOM_IN.contains(x, y) {
                    viewer.zoom_by(true);
                } else if delete {
                    match disk::discard(&self.roots, &path) {
                        Ok(()) => {
                            self.open = None;
                            self.note = "Moved to the recycle bin".into();
                            self.reload();
                        }
                        Err(error) => self.failed(&error),
                    }
                }
            }
            Some(Opened::Text(editor)) => {
                let save = editor.unsaved && view::SAVE.contains(x, y);
                let Some(Opened::Text(editor)) = &mut self.open else {
                    return;
                };
                let bottom = if self.typing { KEYBOARD } else { HEIGHT };
                if self.typing && view::DONE.contains(x, y) {
                    self.typing = false;
                } else if save {
                    let job = editor.save();
                    self.typing = false;
                    self.begin(job);
                } else if view::track(bottom).contains(x, y) {
                    editor.jump(y as u32 - view::PAGE, bottom - view::PAGE);
                } else if y >= view::PAGE as i32 && editor.writable {
                    editor.place_cursor(x, y);
                    self.typing = true;
                }
            }
            Some(Opened::Archive(path, _)) => {
                if view::EXTRACT.contains(x, y) && writable(path) {
                    let path = path.clone();
                    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
                    let folder = disk::free(path.parent().unwrap_or(&path), &stem);
                    self.open = None;
                    self.begin(Job::unpack(&path, &folder));
                }
            }
            Some(Opened::Other(item)) if view::EXTRACT.contains(x, y) => {
                let path = item.path.clone();
                self.details(&[path]);
            }
            Some(Opened::Other(_)) | None => {}
        }
    }

    pub(super) fn tap_list(&mut self, x: i32, y: i32, device: &mut Device) {
        if self.at == At::Storage {
            if let Some(crumb) = self.crumbs().into_iter().find(|c| c.2.contains(x, y)) {
                self.go_to(crumb.0);
            } else if view::FREE.contains(x, y) && self.usage.free.is_empty() {
                device.ask(Permission::StorageInfo);
                self.usage.free = device.volumes().unwrap_or_default();
            } else if let Some(at) =
                (0..self.usage.biggest.len()).find(|&at| view::big(at).contains(x, y))
            {
                let item = self.usage.biggest[at].0.clone();
                match self.roots.locate(&item.path) {
                    Some((root, rest)) if item.folder => self.go(At::Folder(root, rest)),
                    _ => self.open_item(&item),
                }
            }
            return;
        }
        let actions = self.actions();
        let action = (0..actions.len()).find(|&at| view::action(actions.len(), at).contains(x, y));
        if let Some(at) = action {
            self.act(actions[at]);
            if self.dialog.is_none() && self.job.is_none() {
                self.reload();
            }
        } else if self.selecting && view::MORE.contains(x, y) {
            self.selected = self.items.iter().map(|item| item.path.clone()).collect();
        } else if !self.selecting && view::MORE.contains(x, y) {
            self.typing = false;
            self.dialog = Some(Dialog::Menu(self.menu()));
        } else if !self.selecting && view::SEARCH.contains(x, y) {
            self.typing = self.query.is_none();
            self.query = self.query.is_none().then(String::new);
            self.scroll = 0;
            self.reload();
        } else if let Some((depth, _, _)) = self
            .crumbs()
            .into_iter()
            .find(|crumb| self.query.is_none() && !self.selecting && crumb.2.contains(x, y))
        {
            self.go_to(depth);
        } else if let Some(at) = self.entry_at(x, y) {
            let item = self.items[at].clone();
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
        } else if y >= KEYBOARD.min(HEIGHT) as i32 {
            self.typing = false;
        }
    }
}
