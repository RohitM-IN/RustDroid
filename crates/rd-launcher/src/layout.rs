//! Where things are on the home screen and in the app drawer. The screen test taps these.

use rd_ui::{Rect, screen_size};

/// Side of an application icon.
pub const ICON: u32 = 112;
pub const COLUMNS: usize = 4;
/// Applications in the dock, which every page shows.
pub const DOCK: usize = 4;
/// The first page has the clock above; the others have only applications.
const FIRST_PAGE: usize = 8;
const PAGE: usize = 20;

pub const TILE: (u32, u32) = (162, 180);
pub const ROW: u32 = 190;

/// The panel behind the dock.
pub const DOCK_PANEL: Rect = Rect::new(24, 1180, 672, 156);
/// Where the page dots are.
pub const DOTS: u32 = 1140;

/// The drawer covers the screen below this when open.
pub const DRAWER_TOP: u32 = 72;
/// Measured from the top of the drawer.
pub const FIELD: Rect = Rect::new(32, 68, 656, 88);
pub const GRID_TOP: u32 = 188;

/// The icon of the application at `index` in the dock.
pub const fn dock(index: usize) -> Rect {
    Rect::new(58 + index as u32 * 164, 1202, ICON, ICON)
}

/// The tile at `index` of a grid whose first row is at `top`.
pub const fn tile(index: usize, top: u32) -> Rect {
    let (column, row) = ((index % COLUMNS) as u32, (index / COLUMNS) as u32);
    Rect::new(36 + column * TILE.0, top + row * ROW, TILE.0, TILE.1)
}

/// How many pages hold `count` applications, not counting the dock's.
pub fn pages(count: usize) -> usize {
    1 + count.saturating_sub(DOCK + FIRST_PAGE).div_ceil(PAGE)
}

/// Which applications of the list are on a page.
pub fn on_page(page: usize, count: usize) -> std::ops::Range<usize> {
    let (start, size) = match page {
        0 => (DOCK, FIRST_PAGE),
        _ => (DOCK + FIRST_PAGE + (page - 1) * PAGE, PAGE),
    };
    start.min(count)..(start + size).min(count)
}

/// The top of a page's first row.
pub const fn page_top(page: usize) -> u32 {
    if page == 0 { 700 } else { 120 }
}

/// Which application of the list is at a place on the home screen.
pub fn home_at(x: i32, y: i32, page: usize, count: usize) -> Option<usize> {
    if let Some(at) = (0..count.min(DOCK)).find(|&i| dock(i).contains(x, y)) {
        return Some(at);
    }
    let range = on_page(page, count);
    let start = range.start;
    range
        .into_iter()
        .find(|i| tile(i - start, page_top(page)).contains(x, y))
}

/// How far a drawer grid of `count` can scroll when `height` of it shows.
pub fn most_scroll(count: usize, height: u32) -> u32 {
    (count.div_ceil(COLUMNS) as u32 * ROW).saturating_sub(height)
}

/// The height of the drawer's grid on screen, above the bar or the keyboard.
pub fn grid_height(keyboard: u32) -> u32 {
    screen_size().1 - rd_interfaces::window::bar_height() - keyboard - DRAWER_TOP - GRID_TOP
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn applications_are_found_by_position() {
        assert_eq!(home_at(114, 1258, 0, 4), Some(0));
        assert_eq!(home_at(606, 1258, 0, 4), Some(3));
        assert_eq!(home_at(117, 780, 0, 4), None);
        assert_eq!(home_at(117, 780, 0, 6), Some(4));
        assert_eq!(home_at(279, 780, 0, 6), Some(5));
        assert_eq!(home_at(117, 180, 1, 13), Some(12));
    }

    #[test]
    fn every_application_has_one_place() {
        for count in [0, 3, 4, 12, 13, 32, 60] {
            let placed: Vec<_> = (0..pages(count)).flat_map(|p| on_page(p, count)).collect();
            assert_eq!(placed, (count.min(DOCK)..count).collect::<Vec<_>>());
        }
    }
}
