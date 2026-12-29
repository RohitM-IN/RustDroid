//! What a screen is called, and the way to it.

use crate::{At, Files};

impl Files {
    pub(crate) fn title(&self) -> String {
        if self.selecting {
            return format!("{} selected", self.selected.len());
        }
        match &self.at {
            At::Home => "Files".into(),
            At::Folder(root, rest) => rest.file_name().map_or_else(
                || root.name().into(),
                |name| name.to_string_lossy().into_owned(),
            ),
            At::Category(category) => category.name().into(),
            At::Favourites => "Favourites".into(),
            At::Bin => "Recycle bin".into(),
            At::Storage => "Storage".into(),
        }
    }

    /// What tells one list from another.
    pub(crate) fn place(&self) -> String {
        match &self.at {
            At::Home => "home".into(),
            At::Folder(root, rest) => format!("{} {}", root.name(), rest.display()),
            At::Category(category) => category.name().into(),
            At::Favourites => "favourites".into(),
            At::Bin => "bin".into(),
            At::Storage => "storage".into(),
        }
    }

    /// The way to where this is, from the home screen: how deep in its place each part is
    /// (`None` for home) and its name.
    pub(crate) fn crumbs(&self) -> Vec<(Option<usize>, String)> {
        let mut parts = vec![(None, "Files".to_owned())];
        match &self.at {
            At::Home => return Vec::new(),
            At::Folder(root, rest) => {
                let path: Vec<String> = rest
                    .iter()
                    .map(|part| part.to_string_lossy().into_owned())
                    .collect();
                let deep = path.len();
                parts.push((Some(0), root.name().to_owned()));
                // Of the folders, the one above and this one.
                for depth in (deep.saturating_sub(1)..=deep).filter(|&depth| depth > 0) {
                    let name = &path[depth - 1];
                    let name = if depth + 1 == deep && depth > 1 {
                        format!("\u{2026} {name}")
                    } else {
                        name.clone()
                    };
                    parts.push((Some(depth), name));
                }
            }
            _ => parts.push((Some(0), self.title())),
        }
        parts
    }
}
