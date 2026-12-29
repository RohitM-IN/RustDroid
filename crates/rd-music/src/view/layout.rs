//! Where on the screen each thing is.

use rd_sdk::{HEIGHT, Rect};

/// The two ways of listing: all the songs, and by folder.
pub const TABS: Rect = Rect::new(40, 204, 640, 80);

pub const FOLDERS_TAB: u32 = 360;

/// The heading of an opened folder, which leads back.
pub const UP: Rect = Rect::new(20, 48, 680, 144);

pub const SHUFFLE_ALL: Rect = Rect::new(40, 308, 640, 100);

pub(super) const LIST_TOP: u32 = 432;

pub(super) const ROW: u32 = 128;

pub const MINI: Rect = Rect::new(20, 1208, 680, 140);

pub const MINI_PLAY: Rect = Rect::new(500, 1230, 96, 96);

pub const MINI_NEXT: Rect = Rect::new(596, 1230, 96, 96);

pub const CLOSE: Rect = Rect::new(20, 44, 112, 112);

pub(super) const COVER: Rect = Rect::new(80, 156, 560, 560);

pub const SEEK: Rect = Rect::new(56, 894, 608, 12);

pub const SEEK_TOUCH: Rect = Rect::new(24, 858, 672, 84);

pub const SHUFFLE: Rect = Rect::new(36, 1028, 112, 112);

pub const PREVIOUS: Rect = Rect::new(164, 1024, 120, 120);

pub const PLAY: Rect = Rect::new(286, 1010, 148, 148);

pub const NEXT: Rect = Rect::new(436, 1024, 120, 120);

pub const REPEAT: Rect = Rect::new(572, 1028, 112, 112);

pub const VOLUME: Rect = Rect::new(120, 1244, 480, 12);

pub const VOLUME_TOUCH: Rect = Rect::new(56, 1204, 608, 92);

/// Where the list ends: at the small player, if it is there.
pub(super) fn bottom(player: bool) -> u32 {
    if player { MINI.y - 8 } else { HEIGHT }
}

pub fn most_scroll(count: usize, player: bool) -> i32 {
    let room = bottom(player) - LIST_TOP;
    (count as u32 * ROW).saturating_sub(room) as i32
}

pub fn row_at(x: i32, y: i32, scroll: i32, count: usize) -> Option<usize> {
    if x < 0 || y < LIST_TOP as i32 {
        return None;
    }
    let at = ((y - LIST_TOP as i32 + scroll) / ROW as i32) as usize;
    (at < count).then_some(at)
}

/// How far along a slider `x` is, out of 1000.
pub fn along(slider: Rect, x: i32) -> u32 {
    let from = (x.max(0) as u32).saturating_sub(slider.x).min(slider.width);
    from * 1000 / slider.width
}
