//! How a page of Settings looks. The list is a column of blocks; only those on screen are
//! drawn, and each is kept once drawn, so that a long page costs no more to scroll than a short
//! one.
//!
//! - `layout`: where the blocks go.
//! - `blocks`: what each block looks like.
//! - `icons`, `keyboard`, `colours`: parts of that.
//! - Here: the whole screen, put together from them.

mod blocks;
mod colours;
mod icons;
mod keyboard;
mod layout;

use blocks::draw_block;
use colours::Colours;
use rd_interfaces::window::BAR_HEIGHT;
use rd_ui::SCREEN;
use rd_ui::theme::Theme;
use rd_ui::{Canvas, Font, Fonts, Rect, keyboard as keys};
use std::collections::HashMap;

pub use keyboard::{KEYBOARD, Keyboard, Typed};
pub use layout::{Block, Placed, block_at, height, layout, visible};

/// The window's height.
pub const HEIGHT: u32 = SCREEN.1 - BAR_HEIGHT;
/// The bar at the top, which stays; the list scrolls beneath it.
pub const BAR: u32 = 112;
pub const BACK: Rect = Rect::new(24, 16, 80, 80);
/// The search box in the bar of the search page.
const FIELD: Rect = Rect::new(120, 16, 576, 80);
/// Four rows of keys and the space under them.
const KEYBOARD_HEIGHT: u32 = 4 * 96 + 16;
/// Left and right of the list.
const MARGIN: u32 = 24;
const WIDTH: u32 = SCREEN.0 - 2 * MARGIN;
/// Blocks kept drawn: several screens' worth.
const KEPT: usize = 48;

/// `text`, shortened with an ellipsis if it is wider than `width`.
fn fit(font: &Font, text: &str, size: f32, width: u32) -> String {
    if font.width(text, size) <= width {
        return text.into();
    }
    let mut short = text.to_owned();
    while short.pop().is_some() && font.width(&format!("{short}…"), size) > width {}
    format!("{short}…")
}

/// The blocks already drawn.
#[derive(Default)]
pub struct Drawn {
    /// What they were drawn under.
    theme: Option<Theme>,
    blocks: HashMap<(Block, bool), Canvas>,
}

/// What is on screen besides the list.
pub struct Frame<'a> {
    pub placed: &'a [Placed],
    pub scroll: u32,
    /// The index of the block being pressed.
    pub pressed: Option<usize>,
    pub title: &'a str,
    pub back: bool,
    /// What has been typed, on the search page.
    pub query: Option<&'a str>,
    /// The keyboard of the search page.
    pub keyboard: &'a Keyboard,
}

impl Frame<'_> {
    /// Where the list ends.
    pub fn bottom(&self) -> u32 {
        if self.query.is_some() {
            KEYBOARD
        } else {
            HEIGHT
        }
    }

    /// How far the list can be scrolled.
    pub fn most(&self) -> u32 {
        height(self.placed).saturating_sub(self.bottom() - BAR)
    }

    pub fn draw(&self, canvas: &mut Canvas, fonts: &Fonts, theme: Theme, drawn: &mut Drawn) {
        let colours = Colours::of(theme);
        let bottom = self.bottom();
        canvas.fill(Rect::new(0, 0, SCREEN.0, HEIGHT), colours.page);

        let shown = visible(self.placed, self.scroll, self.scroll + bottom - BAR);
        if drawn.theme != Some(theme) || drawn.blocks.len() + shown.len() > KEPT {
            drawn.theme = Some(theme);
            drawn.blocks.clear();
        }
        let first = self
            .placed
            .partition_point(|p| p.y + p.height <= self.scroll);
        for (index, placed) in (first..).zip(shown) {
            let pressed = self.pressed == Some(index);
            let picture = drawn
                .blocks
                .entry((placed.block.clone(), pressed))
                .or_insert_with(|| {
                    draw_block(fonts, colours, &placed.block, placed.height, pressed)
                });
            let y = BAR as i32 + placed.y as i32 - self.scroll as i32;
            canvas.blit(picture, MARGIN, y, BAR, bottom);
        }

        if self.back {
            canvas.round(BACK, 40.0, colours.card, 255);
            canvas.chevron_left(BACK, theme.text);
        }
        if let Some(query) = self.query {
            canvas.round(FIELD, 40.0, colours.card, 255);
            let (text, colour) = if query.is_empty() {
                ("Search settings", theme.muted)
            } else {
                (query, theme.text)
            };
            let text = fit(&fonts.regular, text, 32.0, FIELD.width - 64);
            canvas.text(&fonts.regular, &text, FIELD.x + 32, 38, 32.0, colour);
            let card = (colours.card, 255);
            let look = self.keyboard.look();
            keys::draw(canvas, fonts, KEYBOARD, look, card, theme);
            self.keyboard.draw_touched(canvas, fonts, theme);
        } else if self.scroll > 80 {
            // The large title has gone under the bar.
            let title = fit(&fonts.semibold, self.title, 34.0, 520);
            canvas.text(&fonts.semibold, &title, 128, 36, 34.0, theme.text);
        }
    }
}
