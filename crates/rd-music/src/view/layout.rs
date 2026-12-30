//! Where on the screen each thing is.

use rd_sdk::{Rect, across, rect, sized};

/// The two ways of listing: all the songs, and by folder.
pub fn tabs_area() -> Rect {
    rect(40, 204, 640, 80)
}

pub fn folders_tab() -> u32 {
    across(360)
}

/// The heading of an opened folder, which leads back.
pub fn up_area() -> Rect {
    rect(20, 48, 680, 144)
}

pub fn shuffle_all_area() -> Rect {
    rect(40, 308, 640, 100)
}

pub(super) fn list_top() -> u32 {
    sized(432)
}

pub(super) fn row_height() -> u32 {
    sized(128)
}

pub fn mini_area() -> Rect {
    rect(20, 1208, 680, 140)
}

pub fn mini_play_area() -> Rect {
    rect(500, 1230, 96, 96)
}

pub fn mini_next_area() -> Rect {
    rect(596, 1230, 96, 96)
}

pub fn close_area() -> Rect {
    rect(20, 44, 112, 112)
}

pub(super) fn cover_area() -> Rect {
    rect(80, 156, 560, 560)
}

pub fn seek_area() -> Rect {
    rect(56, 894, 608, 12)
}

pub fn seek_touch_area() -> Rect {
    rect(24, 858, 672, 84)
}

pub fn shuffle_area() -> Rect {
    rect(36, 1028, 112, 112)
}

pub fn previous_area() -> Rect {
    rect(164, 1024, 120, 120)
}

pub fn play_area() -> Rect {
    rect(286, 1010, 148, 148)
}

pub fn next_area() -> Rect {
    rect(436, 1024, 120, 120)
}

pub fn repeat_area() -> Rect {
    rect(572, 1028, 112, 112)
}

pub fn volume_area() -> Rect {
    rect(120, 1244, 480, 12)
}

pub fn volume_touch_area() -> Rect {
    rect(56, 1204, 608, 92)
}

/// Where the list ends: at the small player, if it is there.
pub(super) fn bottom(player: bool) -> u32 {
    if player {
        mini_area().y - sized(8)
    } else {
        rd_sdk::area().height
    }
}

/// The first row in sight when scrolled that far, and how many can be.
pub fn rows_in_sight(scroll: i32) -> (usize, usize) {
    let first = scroll.max(0) as u32 / row_height();
    let count = (rd_sdk::area().height - list_top()) / row_height() + 2;
    (first as usize, count as usize)
}

pub fn most_scroll(count: usize, player: bool) -> i32 {
    let room = bottom(player) - list_top();
    (count as u32 * row_height()).saturating_sub(room) as i32
}

pub fn row_at(x: i32, y: i32, scroll: i32, count: usize) -> Option<usize> {
    if x < 0 || y < list_top() as i32 {
        return None;
    }
    let at = ((y - list_top() as i32 + scroll) / row_height() as i32) as usize;
    (at < count).then_some(at)
}

pub use rd_sdk::along;
