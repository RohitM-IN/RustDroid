//! Where on the screen the parts are.

use crate::disk::Root;
use crate::{At, Files};
use rd_sdk::{Rect, across, rect, sized};

/// What Files has of the screen.
fn screen() -> Rect {
    rd_sdk::area()
}

pub const WHITE: u32 = 0xFF_FFFF;

pub(super) const DANGER: u32 = 0xE5_484D;

pub fn search_area() -> Rect {
    rect(480, 56, 96, 96)
}

/// "More", or "All" while choosing.
pub fn more_area() -> Rect {
    rect(588, 56, 96, 96)
}

pub fn save_area() -> Rect {
    rect(516, 56, 168, 96)
}

/// Puts the keyboard away.
pub fn done_area() -> Rect {
    rect(332, 56, 168, 96)
}

/// Where lists begin, below the heading.
pub(super) fn list_top() -> u32 {
    sized(248)
}

/// Where the text of the editor begins, and the height of its lines.
pub fn page_top() -> u32 {
    sized(176)
}

pub fn line_height() -> u32 {
    sized(44)
}

/// A tile of the grid, and the space from one row of them to the next.
pub(super) fn tile_width() -> u32 {
    sized(312)
}

pub(super) fn tile_height() -> u32 {
    sized(300)
}

pub(super) fn tile_step() -> u32 {
    sized(324)
}

/// A row of the list.
pub(super) fn row_height() -> u32 {
    sized(112)
}

pub fn hero_area() -> Rect {
    rect(36, 200, 648, 300)
}

pub(super) fn shared_area() -> Rect {
    rect(36, 690, 312, 210)
}

pub(super) fn card_area() -> Rect {
    rect(372, 690, 312, 210)
}

pub(super) fn shared_alone_area() -> Rect {
    rect(36, 690, 648, 210)
}

pub(super) fn system_area() -> Rect {
    rect(36, 920, 648, 130)
}

pub fn favourites_area() -> Rect {
    rect(36, 1070, 312, 130)
}

pub fn bin_area() -> Rect {
    rect(372, 1070, 312, 130)
}

pub(super) fn bar_area() -> Rect {
    rect(36, 1216, 648, 128)
}

pub fn zoom_out_area() -> Rect {
    rect(36, 1232, 120, 104)
}

pub fn zoom_in_area() -> Rect {
    rect(172, 1232, 120, 104)
}

pub fn view_delete_area() -> Rect {
    rect(440, 1232, 244, 104)
}

pub fn extract_area() -> Rect {
    rect(180, 1232, 360, 104)
}

pub fn free_area() -> Rect {
    rect(36, 310, 648, 100)
}

/// The chip of a category on the home screen.
pub fn chip(at: usize) -> Rect {
    Rect::new(
        across(36) + at as u32 * sized(166),
        sized(524),
        sized(150),
        sized(100),
    )
}

/// Where a tap goes to that part of a text.
pub fn track(bottom: u32) -> Rect {
    Rect::new(
        screen().width - sized(48),
        page_top(),
        sized(48),
        bottom - page_top(),
    )
}

/// One of `count` actions in the bar at the bottom.
pub fn action(count: usize, at: usize) -> Rect {
    let width = bar_area().width / count.max(1) as u32;
    Rect::new(
        bar_area().x + at as u32 * width,
        bar_area().y,
        width,
        bar_area().height,
    )
}

/// The row of one of the biggest things on the storage screen.
pub fn big(at: usize) -> Rect {
    Rect::new(
        across(36),
        sized(500) + at as u32 * row_height(),
        sized(648),
        row_height(),
    )
}

impl Files {
    pub fn place_area(&self, root: Root) -> Rect {
        let card = self.roots.has(Root::Card);
        match root {
            Root::Shared if card => shared_area(),
            Root::Shared => shared_alone_area(),
            Root::Card => card_area(),
            Root::System => system_area(),
        }
    }

    pub(super) fn step(&self) -> (usize, u32, u32) {
        if self.rows {
            (1, row_height(), row_height())
        } else {
            (2, tile_height(), tile_step())
        }
    }

    pub fn most(&self) -> u32 {
        let (across, _, step) = self.step();
        let rows = self.items.len().div_ceil(across) as u32;
        let bar = if self.actions().is_empty() {
            0
        } else {
            bar_area().height
        };
        (rows * step + bar).saturating_sub(screen().height - list_top() - sized(80))
    }

    /// Where an entry is, if any of it shows below the heading.
    pub fn cell(&self, at: usize) -> Option<Rect> {
        let (across, height, step) = self.step();
        let x = rd_sdk::across(36) + (at % across) as u32 * (tile_width() + sized(24));
        let width = if self.rows { sized(648) } else { tile_width() };
        let y = (list_top() + (at / across) as u32 * step).checked_sub(self.scroll)?;
        (y + height > list_top() && y < screen().height).then(|| Rect::new(x, y, width, height))
    }

    pub fn entry_at(&self, x: i32, y: i32) -> Option<usize> {
        if y < list_top() as i32 {
            return None;
        }
        (0..self.items.len()).find(|&at| self.cell(at).is_some_and(|a| a.contains(x, y)))
    }

    /// The way to where this is, from the home screen: how deep in its place each part is
    /// (`None` for home), its name and its chip.
    pub fn crumbs(&self) -> Vec<(Option<usize>, String, Rect)> {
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
        let count = parts.len() as u32;
        let width = ((sized(648) - (count - 1) * sized(24)) / count).min(sized(200));
        (0..)
            .zip(parts)
            .map(|(at, (depth, name))| {
                let area = Rect::new(
                    across(36) + at * (width + sized(24)),
                    sized(168),
                    width,
                    sized(56),
                );
                (depth, name, area)
            })
            .collect()
    }

    pub(super) fn title(&self) -> String {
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
}
