//! A folder or category: rows or tiles, of which only those on screen are made.

use super::{Msg, kind_colour};
use crate::browse::Previews;
use crate::disk::{Item, Roots};
use crate::{At, Files, Kind, Preview, Sort, date, size};
use rd_sdk::Keys;
use rd_sdk::design::{self, Art, Page, Shows, Tile, Tone};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::rc::Rc;

/// What the rows are made from, kept apart from the application's state.
struct Listing {
    items: Rc<Vec<Item>>,
    selected: BTreeSet<PathBuf>,
    selecting: bool,
    roots: Rc<Roots>,
    folder: Option<PathBuf>,
    bin: bool,
    by_date: bool,
    previews: Previews,
}

/// The picture of a file in a row.
pub(super) fn mark(item: &Item) -> Art {
    let kind = Kind::of(item);
    if item.folder {
        return Art::Folder(kind_colour(kind));
    }
    let letters = item.extension().to_uppercase().chars().take(4).collect();
    Art::Tag(letters, kind_colour(kind))
}

impl Listing {
    fn of(files: &Files) -> Self {
        Self {
            items: Rc::clone(&files.items),
            selected: files.selected.clone(),
            selecting: files.selecting,
            roots: Rc::clone(&files.roots),
            folder: files.folder(),
            bin: files.at == At::Bin,
            by_date: files.sort == Sort::Date,
            previews: files.previews.clone(),
        }
    }

    fn about(&self, item: &Item) -> String {
        // Away from its own folder, say where it is.
        let elsewhere = self.folder.as_deref() != item.path.parent() && !self.bin;
        let detail = if item.folder {
            "Folder".into()
        } else if self.by_date {
            format!("{} \u{b7} {}", size(item.size), date(item.changed))
        } else {
            size(item.size)
        };
        match item.path.parent().filter(|_| elsewhere) {
            Some(parent) => format!("{detail} \u{b7} {}", self.roots.describe(parent)),
            None => detail,
        }
    }

    fn row(&self, at: usize) -> design::Item<Msg> {
        let item = &self.items[at];
        let row = design::item(item.name.as_str())
            .detail(self.about(item))
            .art(mark(item))
            .tap(Msg::Entry(at))
            .hold(Msg::Hold(at));
        if self.selecting {
            row.selected(self.selected.contains(&item.path))
        } else {
            row
        }
    }

    fn tile(&self, at: usize) -> Tile<Msg> {
        let item = &self.items[at];
        let shows = match self.previews.of(item) {
            Preview::Picture(picture) => Shows::Image(picture),
            Preview::Lines(lines) if !lines.is_empty() => Shows::Lines(lines.to_vec()),
            _ => Shows::Art(mark(item)),
        };
        let tile = Tile::new(item.name.as_str(), shows)
            .detail(self.about(item))
            .tap(Msg::Entry(at))
            .hold(Msg::Hold(at));
        if self.selecting {
            tile.selected(self.selected.contains(&item.path))
        } else {
            tile
        }
    }
}

pub(super) fn page(files: &Files) -> Page<Msg> {
    // Not the title, which counts what is chosen: choosing does not move the list.
    let mut page = Page::new(files.title()).key(files.place());
    page = if files.selecting {
        page.action("All", Msg::SelectAll)
    } else {
        page.action("Search", Msg::Search).action("More", Msg::More)
    };
    for action in files.actions() {
        let tone = match action {
            "Delete" => Tone::Danger,
            "Paste here" | "Restore" => Tone::Usual,
            _ => Tone::Quiet,
        };
        page = page.tool(action, Msg::Act(action), tone);
    }
    page = match &files.query {
        Some(query) => {
            let page = page
                .field(query, "Search here and below", Msg::Query)
                .keyboard(Keys::Search)
                .submit(Msg::Searched);
            if files.typing { page.focus() } else { page }
        }
        None => page.crumbs(
            files
                .crumbs()
                .into_iter()
                .map(|(depth, name)| (name, Msg::Crumb(depth))),
        ),
    };
    if files.items.is_empty() {
        let empty = match (&files.query, &files.at) {
            (Some(_), _) => "No matches",
            (None, At::Favourites) => "Add a folder from its menu",
            _ => "Nothing here yet",
        };
        return page.empty(empty, "");
    }
    let listing = Listing::of(files);
    let count = listing.items.len();
    if files.rows {
        page.list(count, true, move |at| listing.row(at))
    } else {
        page.tiles(count, 2, move |at| listing.tile(at))
    }
}
