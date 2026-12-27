//! What can be done with what is chosen: the menu, the dialogs and the bar at the bottom.

use super::*;

impl Files {
    /// The choices behind the "more" button.
    pub(super) fn menu(&self) -> Vec<&'static str> {
        let mut options = Vec::new();
        if self.selecting {
            let one = self.selected.len() == 1;
            let only = self.selected.first().and_then(|p| Item::at(p.clone()));
            if one && !self.read_only() {
                options.push("Rename");
            }
            options.push("Details");
            if !self.read_only() {
                options.push("Compress to zip");
            }
            if let Some(item) = only.filter(|_| one) {
                if Kind::of(&item) == Kind::Text && self.writable(&item.path) {
                    options.push("Open in Notes");
                }
                if item.folder {
                    options.push(if self.favourites.contains(&item.path) {
                        "Remove from favourites"
                    } else {
                        "Add to favourites"
                    });
                }
            }
            return options;
        }
        if self.at == At::Bin {
            return vec!["Empty recycle bin"];
        }
        if let Some(folder) = self.folder()
            && !self.read_only()
        {
            options.extend(["New folder", "New text file"]);
            options.push(if self.favourites.contains(&folder) {
                "Remove from favourites"
            } else {
                "Add to favourites"
            });
        }
        options.push("Select");
        options.push(if self.rows {
            "View as grid"
        } else {
            "View as list"
        });
        options.push(match self.sort {
            Sort::Name => "Sort by size",
            Sort::Size => "Sort by date",
            Sort::Date => "Sort by name",
        });
        if self.folder().is_some() {
            options.push("Folder details");
        }
        options
    }

    pub(super) fn choose(&mut self, option: &str, device: &mut Device) {
        let chosen: Vec<PathBuf> = self.selected.iter().cloned().collect();
        let here = self.folder();
        match option {
            "New folder" => self.name_something(Naming::Folder, String::new()),
            "New text file" => self.name_something(Naming::File, String::new()),
            "Rename" => {
                if let Some(path) = chosen.into_iter().next() {
                    let name = path.file_name().unwrap_or_default();
                    let name = name.to_string_lossy().into_owned();
                    self.name_something(Naming::Rename(path), name);
                }
            }
            "Compress to zip" => self.name_something(Naming::Archive(chosen), "Archive".into()),
            "Details" => self.details(&chosen),
            "Folder details" => {
                if let Some(folder) = here {
                    self.details(&[folder]);
                }
            }
            "Open in Notes" => {
                if let Some(path) = chosen.first().and_then(|p| p.to_str())
                    && !device.open_in("com.rustdroid.notes", path)
                {
                    self.note = "Notes could not be opened".into();
                }
            }
            "Add to favourites" | "Remove from favourites" => {
                let folder = if self.selecting {
                    chosen.into_iter().next()
                } else {
                    here
                };
                if let Some(folder) = folder {
                    if let Some(at) = self.favourites.iter().position(|f| f == &folder) {
                        self.favourites.remove(at);
                        self.note = "Removed from favourites".into();
                    } else {
                        self.favourites.push(folder);
                        self.note = "Added to favourites".into();
                    }
                    self.keep_favourites(&device.storage());
                }
            }
            "Select" => self.selecting = true,
            "View as grid" | "View as list" => {
                self.rows = !self.rows;
                self.scroll = 0;
            }
            "Sort by name" | "Sort by size" | "Sort by date" => {
                self.sort = match self.sort {
                    Sort::Name => Sort::Size,
                    Sort::Size => Sort::Date,
                    Sort::Date => Sort::Name,
                };
                self.note = format!("Sorted by {}", self.sort.name());
            }
            "Empty recycle bin" => self.dialog = Some(Dialog::Confirm(Sure::EmptyBin)),
            _ => {}
        }
    }

    pub(super) fn name_something(&mut self, naming: Naming, name: String) {
        self.dialog = Some(Dialog::Name(naming, name));
        self.typing = true;
    }

    /// Does what was asked about.
    pub(super) fn confirm(&mut self) {
        let Some(dialog) = self.dialog.take() else {
            return;
        };
        self.typing = false;
        match dialog {
            Dialog::Name(naming, name) => self.named(naming, name.trim()),
            Dialog::Confirm(sure) => {
                let paths = match sure {
                    Sure::Delete(paths) => paths,
                    Sure::EmptyBin => disk::discarded(&self.roots)
                        .into_iter()
                        .map(|item| item.path)
                        .collect(),
                };
                // Each is in a place of its own in the bin, which goes with it.
                let slots: Vec<PathBuf> = paths
                    .iter()
                    .filter_map(|path| path.parent().map(Path::to_owned))
                    .collect();
                self.selected.clear();
                self.selecting = false;
                self.begin(Ok(Job::delete(&slots)));
            }
            Dialog::Unsaved => {
                if let Some(Opened::Text(editor)) = &self.open {
                    let job = editor.save();
                    self.leaving = true;
                    self.begin(job);
                }
            }
            Dialog::Menu(_) | Dialog::Details(_) => {}
        }
        self.reload();
    }

    pub(super) fn named(&mut self, naming: Naming, name: &str) {
        if !disk::valid_name(name) {
            self.note = "That is not a file name".into();
            return;
        }
        let Some(folder) = self.folder() else {
            // Renaming and packing also work from the other lists.
            let parent = match &naming {
                Naming::Rename(path) => path.parent().map(Path::to_owned),
                Naming::Archive(paths) => {
                    paths.first().and_then(|p| p.parent()).map(Path::to_owned)
                }
                Naming::Folder | Naming::File => None,
            };
            if let Some(parent) = parent {
                self.named_in(&parent, naming, name);
            }
            return;
        };
        self.named_in(&folder, naming, name);
    }

    pub(super) fn named_in(&mut self, folder: &Path, naming: Naming, name: &str) {
        let done = match naming {
            Naming::Folder => std::fs::create_dir(folder.join(name)),
            Naming::File => {
                let name = if name.contains('.') {
                    name.to_owned()
                } else {
                    format!("{name}.txt")
                };
                let path = folder.join(name);
                std::fs::File::create_new(&path).map(|_| {
                    self.open = Editor::load(&path, true).map(Opened::Text);
                    self.typing = true;
                })
            }
            Naming::Rename(path) => disk::rename(&path, name),
            Naming::Archive(paths) => {
                let target = disk::free(folder, &format!("{name}.zip"));
                self.begin(Job::pack(&paths, &target));
                Ok(())
            }
        };
        match done {
            Ok(()) => self.selected.clear(),
            Err(error) => self.failed(&error),
        }
        self.selecting = false;
    }

    /// The actions offered at the bottom.
    pub(super) fn actions(&self) -> Vec<&'static str> {
        if self.selecting {
            if self.at == At::Bin {
                vec!["Restore", "Delete"]
            } else if self.read_only() {
                vec!["Copy", "More"]
            } else {
                vec!["Copy", "Move", "Delete", "More"]
            }
        } else if self.clipboard.is_some() && self.folder().is_some() && !self.read_only() {
            vec!["Cancel", "Paste here"]
        } else {
            Vec::new()
        }
    }

    pub(super) fn act(&mut self, action: &str) {
        let chosen: Vec<PathBuf> = self.selected.iter().cloned().collect();
        if chosen.is_empty() && !matches!(action, "Cancel" | "Paste here") {
            self.note = "Choose something first".into();
            return;
        }
        match action {
            "Copy" | "Move" => {
                self.clipboard = Some(Clipboard {
                    paths: chosen,
                    moving: action == "Move",
                });
                self.selected.clear();
                self.selecting = false;
                self.note = "Open a folder, then paste".into();
            }
            "Delete" if self.at == At::Bin => {
                self.dialog = Some(Dialog::Confirm(Sure::Delete(chosen)));
            }
            "Delete" => {
                let done = chosen
                    .iter()
                    .filter(|path| self.writable(path))
                    .try_for_each(|path| disk::discard(&self.roots, path));
                match done {
                    Ok(()) => self.note = "Moved to the recycle bin".into(),
                    Err(error) => self.failed(&error),
                }
                self.selecting = false;
                println!("[FILES] discarded");
            }
            "Restore" => {
                let done = chosen
                    .iter()
                    .try_for_each(|path| disk::restore(&self.roots, path));
                match done {
                    Ok(()) => self.note = "Restored".into(),
                    Err(error) => self.failed(&error),
                }
                self.selecting = false;
            }
            "More" => self.dialog = Some(Dialog::Menu(self.menu())),
            "Cancel" => self.clipboard = None,
            "Paste here" => {
                if let (Some(clipboard), Some(folder)) = (self.clipboard.take(), self.folder()) {
                    self.begin(Job::copy(&clipboard.paths, &folder, clipboard.moving));
                }
            }
            _ => {}
        }
    }

    /// Goes where a part of the path leads: `None` is home.
    pub(super) fn go_to(&mut self, depth: Option<usize>) {
        match (depth, &self.at) {
            (None, _) => self.go(At::Home),
            (Some(deep), At::Folder(root, rest)) => {
                let (root, rest) = (*root, rest.iter().take(deep).collect());
                println!("[FILES] crumb {deep}");
                self.go(At::Folder(root, rest));
            }
            // Already there.
            _ => {}
        }
    }
}
