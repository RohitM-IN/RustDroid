//! Long lists and grids of tiles, of which only what shows is made.

use super::{Placed, picture_of};
use crate::design::cache::Seen;
use crate::design::paint::item::item;
use crate::design::paint::tile::tile;
use crate::design::parts::{Rows, Tiles};
use crate::design::{Cache, Layout};
use crate::{Rect, Screen};

impl<M: Clone> Layout<'_, M> {
    pub(super) fn rows(
        &self,
        screen: &mut Screen,
        placed: Placed,
        rows: &Rows<M>,
        pressed: Option<(usize, usize)>,
        cache: &mut Cache,
    ) {
        let (units, area) = (self.units, placed.area);
        let (height, gap) = self.row_of(rows.detailed);
        for row in (placed.gone() / (height + gap)) as usize..rows.count {
            let y = placed.y + (row as u32 * (height + gap)) as i32;
            if y >= placed.below as i32 {
                break;
            }
            let made = (rows.make)(row);
            let down = pressed == Some((placed.at, row));
            let mut seen = Seen::item(&made, (area.width, height), down);
            seen.carded = placed.carded;
            let picture = cache.picture(seen, || {
                let detail: Vec<String> = Some(made.detail.clone())
                    .filter(|d| !d.is_empty())
                    .into_iter()
                    .collect();
                let whole = Rect::new(0, 0, area.width, height);
                picture_of(screen, whole, placed.carded, |brush, whole| {
                    let skin = brush.theme.look.skin();
                    item(
                        brush,
                        skin,
                        units,
                        whole,
                        &made,
                        &detail,
                        (down, placed.carded),
                    );
                })
            });
            screen
                .canvas
                .blit(picture, area.x, y, placed.top, placed.below);
        }
    }

    pub(super) fn tiles(
        &self,
        screen: &mut Screen,
        placed: Placed,
        tiles: &Tiles<M>,
        cache: &mut Cache,
    ) {
        let (units, area) = (self.units, placed.area);
        let (wide, high, gap) = self.tile_of(tiles.columns, area.width);
        let first = (placed.gone() / (high + gap) * tiles.columns) as usize;
        for index in first..tiles.count {
            let row = index as u32 / tiles.columns;
            let y = placed.y + (row * (high + gap)) as i32;
            if y >= placed.below as i32 {
                break;
            }
            let made = (tiles.make)(index);
            let x = area.x + (index as u32 % tiles.columns) * (wide + gap);
            let mut seen = Seen::tile(&made, (wide, high));
            seen.carded = placed.carded;
            let picture = cache.picture(seen, || {
                let whole = Rect::new(0, 0, wide, high);
                picture_of(screen, whole, placed.carded, |brush, whole| {
                    tile(brush, units, whole, &made);
                })
            });
            screen.canvas.blit(picture, x, y, placed.top, placed.below);
        }
    }
}
