//! Where on the screen the parts are.

use crate::disk::Root;
use crate::{At, Dialog, Files};
use rd_sdk::{HEIGHT, KEYBOARD, Rect, WIDTH};

pub const WHITE: u32 = 0xFF_FFFF;

pub(super) const DANGER: u32 = 0xE5_484D;

pub const SEARCH: Rect = Rect::new(480, 56, 96, 96);

/// "More", or "All" while choosing.
pub const MORE: Rect = Rect::new(588, 56, 96, 96);

pub const SAVE: Rect = Rect::new(516, 56, 168, 96);

/// Puts the keyboard away.
pub const DONE: Rect = Rect::new(332, 56, 168, 96);

/// Where lists begin, below the heading.
pub(super) const TOP: u32 = 248;

/// Where the text of the editor begins, and the height of its lines.
pub const PAGE: u32 = 176;

pub const LINE: u32 = 44;

/// A tile of the grid, and the space from one row of them to the next.
pub(super) const TILE: u32 = 312;

pub(super) const TALL: u32 = 300;

pub(super) const STEP: u32 = 324;

/// A row of the list.
pub(super) const ROW: u32 = 112;

pub const HERO: Rect = Rect::new(36, 200, 648, 300);

pub(super) const SHARED: Rect = Rect::new(36, 690, 312, 210);

pub(super) const CARD: Rect = Rect::new(372, 690, 312, 210);

pub(super) const SHARED_ALONE: Rect = Rect::new(36, 690, 648, 210);

pub(super) const SYSTEM: Rect = Rect::new(36, 920, 648, 130);

pub const FAVOURITES_TILE: Rect = Rect::new(36, 1070, 312, 130);

pub const BIN_TILE: Rect = Rect::new(372, 1070, 312, 130);

pub(super) const BAR: Rect = Rect::new(36, 1216, 648, 128);

pub const ZOOM_OUT: Rect = Rect::new(36, 1232, 120, 104);

pub const ZOOM_IN: Rect = Rect::new(172, 1232, 120, 104);

pub const VIEW_DELETE: Rect = Rect::new(440, 1232, 244, 104);

pub const EXTRACT: Rect = Rect::new(180, 1232, 360, 104);

pub const FREE: Rect = Rect::new(36, 310, 648, 100);

pub(super) const PROGRESS: Rect = Rect::new(36, 540, 648, 320);

pub const CANCEL_JOB: Rect = Rect::new(210, 730, 300, 100);

/// The chip of a category on the home screen.
pub fn chip(at: usize) -> Rect {
    Rect::new(36 + at as u32 * 166, 524, 150, 100)
}

/// Where a tap goes to that part of a text.
pub fn track(bottom: u32) -> Rect {
    Rect::new(WIDTH - 48, PAGE, 48, bottom - PAGE)
}

/// One of `count` actions in the bar at the bottom.
pub fn action(count: usize, at: usize) -> Rect {
    let width = BAR.width / count.max(1) as u32;
    Rect::new(BAR.x + at as u32 * width, BAR.y, width, BAR.height)
}

pub(super) fn menu_sheet(count: usize) -> Rect {
    let height = count as u32 * 96 + 32;
    Rect::new(36, HEIGHT - 24 - height, 648, height)
}

/// One of `count` choices in a menu.
pub fn option(count: usize, at: usize) -> Rect {
    let sheet = menu_sheet(count);
    Rect::new(sheet.x, sheet.y + 16 + at as u32 * 96, sheet.width, 96)
}

/// The box of a question, above the keyboard if it asks for a name.
pub fn sheet(dialog: &Dialog) -> Rect {
    match dialog {
        Dialog::Name(..) => Rect::new(36, KEYBOARD - 340, 648, 316),
        _ => Rect::new(36, 1028, 648, 316),
    }
}

/// The two answers to a question.
pub fn buttons(sheet: Rect) -> [Rect; 2] {
    let y = sheet.y + sheet.height - 120;
    [
        Rect::new(sheet.x + 28, y, 284, 92),
        Rect::new(sheet.x + 336, y, 284, 92),
    ]
}

/// The row of one of the biggest things on the storage screen.
pub fn big(at: usize) -> Rect {
    Rect::new(36, 500 + at as u32 * ROW, 648, ROW)
}

impl Files {
    pub fn place_area(&self, root: Root) -> Rect {
        let card = self.roots.has(Root::Card);
        match root {
            Root::Shared if card => SHARED,
            Root::Shared => SHARED_ALONE,
            Root::Card => CARD,
            Root::System => SYSTEM,
        }
    }

    pub(super) fn step(&self) -> (usize, u32, u32) {
        if self.rows {
            (1, ROW, ROW)
        } else {
            (2, TALL, STEP)
        }
    }

    pub fn most(&self) -> u32 {
        let (across, _, step) = self.step();
        let rows = self.items.len().div_ceil(across) as u32;
        let bar = if self.actions().is_empty() {
            0
        } else {
            BAR.height
        };
        (rows * step + bar).saturating_sub(HEIGHT - TOP - 80)
    }

    /// Where an entry is, if any of it shows below the heading.
    pub fn cell(&self, at: usize) -> Option<Rect> {
        let (across, height, step) = self.step();
        let x = 36 + (at % across) as u32 * (TILE + 24);
        let width = if self.rows { WIDTH - 72 } else { TILE };
        let y = (TOP + (at / across) as u32 * step).checked_sub(self.scroll)?;
        (y + height > TOP && y < HEIGHT).then(|| Rect::new(x, y, width, height))
    }

    pub fn entry_at(&self, x: i32, y: i32) -> Option<usize> {
        if y < TOP as i32 {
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
        let width = ((648 - (count - 1) * 24) / count).min(200);
        (0..)
            .zip(parts)
            .map(|(at, (depth, name))| {
                let area = Rect::new(36 + at * (width + 24), 168, width, 56);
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
