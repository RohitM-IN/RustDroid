//! The part of a page that scrolls. Each part is drawn by itself, once, and copied in, cut off
//! where the scrolling ends. Of a long list only what shows is made at all.

mod lazy;
mod over;
mod part;

use crate::design::{Block, Cache, Group, Layout};
use crate::{Canvas, Rect, Screen};
use rd_ui::skin::Brush;

/// Where one block is on the screen as it is scrolled, and what of it may be seen.
#[derive(Clone, Copy)]
struct Placed {
    at: usize,
    area: Rect,
    /// Its top on the screen, which may be above what shows.
    y: i32,
    /// The top and bottom of what it may be seen within.
    top: u32,
    below: u32,
    /// Whether it is on a card.
    carded: bool,
}

impl Placed {
    /// How much of the block has scrolled away above.
    fn gone(&self) -> u32 {
        (self.top as i32 - self.y).max(0) as u32
    }
}

/// What a finger or the keyboard is doing with the page.
#[derive(Clone, Copy)]
struct Held {
    /// The block being typed into.
    focus: Option<usize>,
    /// The block, and the row of a list, under a finger.
    pressed: Option<(usize, usize)>,
}

/// A picture of `area`'s size, drawn by `draw`, on the page's background or a card's.
fn picture_of(
    screen: &Screen,
    area: Rect,
    carded: bool,
    draw: impl FnOnce(&mut Brush, Rect),
) -> Canvas {
    let theme = screen.theme;
    let mut canvas = Canvas::new(area.width, area.height);
    let whole = Rect::new(0, 0, area.width, area.height);
    canvas.fill(whole, theme.bottom);
    if carded {
        canvas.round(whole, 0.0, theme.card, theme.card_alpha);
    }
    let mut brush = Brush {
        canvas: &mut canvas,
        fonts: screen.fonts,
        theme,
    };
    draw(&mut brush, whole);
    canvas
}

impl<M: Clone> Layout<'_, M> {
    pub(super) fn scrolling(
        &self,
        screen: &mut Screen,
        focus: Option<usize>,
        pressed: Option<(usize, usize)>,
        cache: &mut Cache,
    ) {
        let held = Held { focus, pressed };
        let sheet = self.sheet().map(|(at, _)| at);
        for at in 0..self.blocks.len().min(self.nodes.len()) {
            let Some(placed) = self.placed(at) else {
                continue;
            };
            if sheet == Some(at) {
                self.finish(screen, 0..at);
                self.lay_sheet(screen, placed);
            }
            self.one(screen, placed, held, cache);
        }
        self.finish(screen, sheet.unwrap_or(0)..self.nodes.len());
        self.light(screen, pressed);
    }

    /// Where the block `at` is now, or `None` if none of it shows.
    fn placed(&self, at: usize) -> Option<Placed> {
        let area = self.blocks[at];
        let y = self.view.y as i32 + area.y as i32 - self.shift[at] - self.scroll as i32;
        // Within the view, and within the boxes that hold it.
        let (top, below) = self.seen_between(at);
        let hidden = y + area.height as i32 <= top as i32 || y >= below as i32 || area.height == 0;
        (!hidden).then_some(Placed {
            at,
            area,
            y,
            top,
            below,
            carded: self.carded[at],
        })
    }

    /// Draws the block, by the way its kind is drawn.
    fn one(&self, screen: &mut Screen, placed: Placed, held: Held, cache: &mut Cache) {
        match &self.nodes[placed.at].block {
            Block::List(rows) => self.rows(screen, placed, rows, held.pressed, cache),
            Block::Tiles(tiles) => self.tiles(screen, placed, tiles, cache),
            Block::Viewer(viewer) => self.viewing(screen, placed, viewer),
            Block::Spinner => self.spinning(screen, placed),
            // Only what they hold is seen.
            Block::Group {
                kind:
                    Group::Row | Group::Column | Group::Scroll(_) | Group::Panes { .. } | Group::Sheet,
                ..
            } => {}
            part => self.still(screen, placed, part, held, cache),
        }
    }
}
