//! Where each part of a page goes: a column of blocks, measured from the top of the list.

use super::{BAR, MARGIN, view_width};
use rd_settings_kit::{Row, Section};

const ROW_WITH_BAR: u32 = 144;
/// Between rows of a group, and between groups.
const JOIN: u32 = 4;
const APART: u32 = 24;
pub(super) const ROW: u32 = 112;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Block {
    /// The large title at the top of a page.
    Title(String),
    /// What opens search.
    SearchBar,
    Header(String),
    Row {
        row: Row,
        first: bool,
        last: bool,
    },
}

/// A block and where it is, from the top of the list.
#[derive(Debug)]
pub struct Placed {
    pub y: u32,
    pub height: u32,
    pub block: Block,
}

/// Puts a page's blocks in a column. `title` is absent on the search page.
pub fn layout(title: Option<&str>, search_bar: bool, sections: Vec<Section>) -> Vec<Placed> {
    let mut placed = Vec::new();
    let mut y = 0;
    let mut put = |y: &mut u32, height, block| {
        placed.push(Placed {
            y: *y,
            height,
            block,
        });
        *y += height;
    };
    if let Some(title) = title {
        put(&mut y, 128, Block::Title(title.into()));
    }
    if search_bar {
        put(&mut y, 96, Block::SearchBar);
        y += APART;
    }
    for section in sections {
        if !section.header.is_empty() {
            put(&mut y, 56, Block::Header(section.header));
        }
        let count = section.rows.len();
        for (at, row) in section.rows.into_iter().enumerate() {
            let height = if row.bar.is_some() { ROW_WITH_BAR } else { ROW };
            let block = Block::Row {
                row,
                first: at == 0,
                last: at + 1 == count,
            };
            put(&mut y, height, block);
            y += JOIN;
        }
        y += APART - JOIN;
    }
    placed
}

/// How tall the whole list is.
pub fn height(placed: &[Placed]) -> u32 {
    placed.last().map_or(0, |p| p.y + p.height + APART)
}

/// The blocks that show between `from` and `to` of the list.
pub fn visible(placed: &[Placed], from: u32, to: u32) -> &[Placed] {
    let start = placed.partition_point(|p| p.y + p.height <= from);
    let end = placed.partition_point(|p| p.y < to);
    &placed[start..end.max(start)]
}

/// The block under a point of the screen, when scrolled this far.
pub fn block_at(placed: &[Placed], x: i32, y: i32, scroll: u32, bottom: u32) -> Option<usize> {
    if !(BAR as i32..bottom as i32).contains(&y)
        || !(MARGIN as i32..(MARGIN + view_width()) as i32).contains(&x)
    {
        return None;
    }
    let at = y as u32 - BAR + scroll;
    let index = placed.partition_point(|p| p.y + p.height <= at);
    placed.get(index).filter(|p| p.y <= at).map(|_| index)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::view_height;

    fn long(rows: usize) -> Vec<Placed> {
        let rows = (0..rows)
            .map(|i| Row::new(format!("Setting {i}"), ""))
            .collect();
        layout(
            Some("Many"),
            false,
            vec![Section {
                header: String::new(),
                rows,
            }],
        )
    }

    #[test]
    fn only_what_is_on_screen_is_looked_at() {
        let placed = long(5000);
        for scroll in [0, 100_000, height(&placed) - 1200] {
            let shown = visible(&placed, scroll, scroll + 1200);
            assert!((1..14).contains(&shown.len()), "{}", shown.len());
        }
    }

    #[test]
    fn blocks_are_found_where_they_are_drawn() {
        let placed = long(20);
        let at = |y, scroll| block_at(&placed, 360, y, scroll, view_height());
        // The title, then rows from 240.
        assert_eq!(at(150, 0), Some(0));
        assert_eq!(at(296, 0), Some(1));
        assert_eq!(at(412, 0), Some(2));
        assert_eq!(at(296, 116), Some(2));
        // Between rows, and under the bar.
        assert_eq!(at(353, 0), None);
        assert_eq!(at(50, 0), None);
    }
}
