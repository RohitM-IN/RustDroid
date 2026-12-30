//! Pictures: shown, among words, on tiles, zoomed, and what stands for things.

use crate::{Gallery, Msg, Screen};
use rd_sdk::design::{
    AppIcon, Drawing, Gesture, Glyph, Height, Image, Page, Paint, Piece, Shows, TextStyle, Tile,
};
use rd_sdk::{Canvas, Picture, Rect};

/// A picture made here, so that the gallery needs no file: a sun over two hills.
#[derive(Clone, PartialEq)]
pub struct Photo(pub Image);

impl Default for Photo {
    fn default() -> Self {
        let area = Rect::new(0, 0, 320, 200);
        let mut canvas = Canvas::new(area.width, area.height);
        canvas.fill(area, 0x2B_2350);
        canvas.circle(230, 70, 34, 0xFF_8A5C);
        canvas.circle(80, 250, 130, 0x2F_9E6B);
        canvas.circle(260, 270, 140, 0x23_7A52);
        Self(Image::new(Picture::of(&canvas, area)))
    }
}

/// Every symbol an application may ask for.
pub fn glyphs(page: Page<Msg>) -> Page<Msg> {
    page.header("Symbols, as applications' icons")
        .tiles(Glyph::ALL.len(), 4, |n| {
            let glyph = Glyph::ALL[n];
            let art = rd_sdk::design::Art::App(AppIcon {
                glyph: Some(glyph),
                colour: glyph.colour(),
            });
            Tile::new(glyph.name(), Shows::Art(art)).tap(Msg::Press)
        })
}

impl Gallery {
    pub fn pictures(&self, page: Page<Msg>) -> Page<Msg> {
        let photo = self.photo.0.clone();
        let shown = photo.clone();
        let tiles = move |n: usize| {
            let (name, shows) = match n {
                0 => ("A picture", Shows::Image(shown.clone())),
                1 => (
                    "A text",
                    Shows::Lines(vec!["Dear you,".into(), "the hills are".into()]),
                ),
                _ => ("Chosen", Shows::Image(shown.clone())),
            };
            let tile = Tile::new(name, shows)
                .detail("Hold me")
                .tap(Msg::Press)
                .hold(Msg::Ask);
            if n == 2 { tile.selected(true) } else { tile }
        };
        let dragged = self.dragged;
        let page = page
            .header("Picture: tap to zoom and move about")
            .picture(photo.clone(), 200, Some(Msg::Go(Screen::Viewer)))
            .rich([
                Piece::new("A small picture "),
                Piece::picture(photo),
                Piece::new(" among the words."),
            ])
            .header("Drawing: drag a finger down it")
            .drawing(
                Drawing::new(Height::Units(120), move |paint: Paint| {
                    let Paint {
                        canvas,
                        theme,
                        area,
                        units,
                        ..
                    } = paint;
                    canvas.round(area, units.px(16) as f32, theme.card, theme.card_alpha);
                    let down = (dragged.max(0) as u32).min(area.height);
                    canvas.fill(Rect::new(0, down, area.width, units.px(4)), theme.accent);
                })
                .key(dragged as u64)
                .drag(Msg::Dragged),
            )
            .header("Tiles: pictures and text")
            .grid_of_tiles(tiles);
        glyphs(page)
    }

    /// One picture to zoom with two fingers and to move.
    pub fn viewer(&self) -> Page<Msg> {
        Page::new("Viewer").back(Msg::Leave).viewer(
            Some(self.photo.0.clone()),
            self.zoom.max(100),
            self.moved,
            Msg::Gesture,
        )
    }

    pub fn gesture(&mut self, gesture: Gesture) {
        match gesture {
            Gesture::Pinch(by, ..) => {
                self.zoom = ((self.zoom.max(100) as f32 * by) as u32).clamp(100, 800);
            }
            Gesture::Pan(across, down) => {
                self.moved = (self.moved.0 + across, self.moved.1 + down);
            }
            Gesture::Swipe(_) => (self.zoom, self.moved) = (100, (0, 0)),
        }
    }
}

/// A few tiles above what follows: `tiles` alone would fill the page.
trait Few {
    fn grid_of_tiles(self, make: impl Fn(usize) -> Tile<Msg> + 'static) -> Self;
}

impl Few for Page<Msg> {
    fn grid_of_tiles(self, make: impl Fn(usize) -> Tile<Msg> + 'static) -> Self {
        self.tiles(3, 3, make)
            .note("A tile can be chosen, held and have a second line.")
            .label("Below the tiles", TextStyle::Detail)
    }
}
