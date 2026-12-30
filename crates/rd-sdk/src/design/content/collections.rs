//! Many of the same thing: rows, tiles and cells.

use crate::design::parts::{Cell, Grid, Rows, Tile, Tiles};
use crate::design::{Block, Height, Item, Page};
use std::rc::Rc;

impl<M> Page<M> {
    pub fn item(self, item: Item<M>) -> Self {
        self.block(Block::Item(item))
    }

    pub fn items(mut self, items: impl IntoIterator<Item = Item<M>>) -> Self {
        for item in items {
            self.tree.push(Block::Item(item));
        }
        self
    }

    /// Rows that a finger drags into another order, by a handle at the end of each. `moved` is
    /// given the place a row was taken from and the one it was put at.
    pub fn reorderable(
        self,
        items: impl IntoIterator<Item = Item<M>>,
        moved: fn(usize, usize) -> M,
    ) -> Self {
        self.column(|column| {
            column.items(items.into_iter().enumerate().map(|(at, mut item)| {
                item.movable = Some((at, moved));
                item
            }))
        })
    }

    /// Items under a header.
    pub fn section(self, header: &str, items: impl IntoIterator<Item = Item<M>>) -> Self {
        self.header(header).items(items)
    }

    /// A long list: `make` is asked only for the rows on screen. `detailed` rows have a second
    /// line.
    pub fn list(
        self,
        count: usize,
        detailed: bool,
        make: impl Fn(usize) -> Item<M> + 'static,
    ) -> Self {
        self.block(Block::List(Rows {
            count,
            detailed,
            make: Rc::new(make),
        }))
    }

    /// A grid of pictures, `columns` across: `make` is asked only for those on screen.
    pub fn tiles(
        self,
        count: usize,
        columns: u32,
        make: impl Fn(usize) -> Tile<M> + 'static,
    ) -> Self {
        self.block(Block::Tiles(Tiles {
            count,
            columns: columns.max(1),
            make: Rc::new(make),
        }))
    }

    /// Buttons in rows of `columns`.
    pub fn grid(self, columns: u32, height: Height, cells: Vec<Cell<M>>) -> Self {
        self.block(Block::Grid(Grid {
            columns: columns.max(1),
            cells,
            height,
        }))
    }
}
