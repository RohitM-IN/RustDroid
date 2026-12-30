//! Thousands of rows, of which only those on screen are made.

use crate::msg::Msg;
use crate::state::Gallery;
use rd_sdk::design::{Art, Page, Shows, Tile, item};

impl Gallery {
    pub(crate) fn long(page: Page<Msg>) -> Page<Msg> {
        page.tiles(6, 3, |n| {
            let shows = Shows::Art(Art::Folder(0x6D_5BD0));
            Tile::new(format!("Folder {n}"), shows).tap(Msg::Press)
        })
        .list(5000, true, |n| {
            item(format!("Row {n}"))
                .detail("Made as it comes into view")
                .art(Art::Tag("TXT".into(), 0x17_9C8B))
                .tap(Msg::Press)
        })
    }
}
