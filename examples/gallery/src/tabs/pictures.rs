//! Pictures: shown, among words, on tiles, and what stands for things.

use crate::msg::Msg;
use crate::state::{Gallery, Screen};
use rd_sdk::Rect;
use rd_sdk::design::{
    AppIcon, Art, Drawing, Glyph, Height, Page, Paint, Piece, Shows, TextStyle, Tile,
};

/// Every symbol an application may ask for.
fn glyphs(page: Page<Msg>) -> Page<Msg> {
    page.header("Symbols, as applications' icons")
        .tiles(Glyph::ALL.len(), 4, |n| {
            let glyph = Glyph::ALL[n];
            let art = Art::App(AppIcon {
                name: None,
                own: None,
                glyph: Some(glyph),
                colour: glyph.colour(),
            });
            Tile::new(glyph.name(), Shows::Art(art)).tap(Msg::Press)
        })
}

impl Gallery {
    pub(crate) fn pictures(&self, page: Page<Msg>) -> Page<Msg> {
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
