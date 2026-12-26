//! Where the application icons are. The screen test taps these.

use rd_ui::Rect;

/// Side of an application icon, at the top centre of its tile.
pub const ICON: u32 = 120;
const COLUMNS: usize = 4;
/// As many as fit above the system bar.
pub const MOST: usize = 12;

/// Where the tile of the application at `index` in the list is.
pub const fn tile(index: usize) -> Rect {
    let (column, row) = ((index % COLUMNS) as u32, (index / COLUMNS) as u32);
    Rect::new(36 + column * 162, 720 + row * 200, 162, 180)
}

/// The panel behind `count` tiles.
pub const fn panel(count: usize) -> Rect {
    let rows = count.div_ceil(COLUMNS) as u32;
    Rect::new(24, 688, 672, rows * 200 + 44)
}

pub const fn icon(tile: Rect) -> Rect {
    Rect::new(tile.x + (tile.width - ICON) / 2, tile.y, ICON, ICON)
}

pub fn tile_at(x: i32, y: i32, count: usize) -> Option<usize> {
    (0..count.min(MOST)).find(|&i| tile(i).contains(x, y))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_are_found_by_position() {
        assert_eq!(tile_at(117, 780, 2), Some(0));
        assert_eq!(tile_at(279, 780, 2), Some(1));
        assert_eq!(tile_at(441, 780, 2), None);
        assert_eq!(tile_at(117, 980, 6), Some(4));
        let last = panel(MOST);
        assert!(last.y + last.height <= rd_ui::SCREEN.1 - 72);
    }
}
