//! How a page of Settings looks. The list is a column of blocks; only those on screen are
//! drawn, and each is kept once drawn, so that a long page costs no more to scroll than a short
//! one.
//!
//! - `layout`: where the blocks go.
//! - `blocks`: what each block looks like.
//! - `icons`, `colours`: parts of that.
//! - Here: the whole screen, put together from them.

mod blocks;
mod colours;
mod icons;
mod layout;

use blocks::draw_block;
use colours::Colours;
use rd_interfaces::window::{BAR_HEIGHT, STATUS_HEIGHT};
use rd_ui::screen_size;
use rd_ui::theme::Theme;
use rd_ui::{Canvas, Font, Fonts, Rect};
use std::collections::HashMap;

pub use layout::{Block, Placed, block_at, height, layout, visible};
pub use rd_ui::keyboard::Typed;

/// The window's height.
pub fn view_height() -> u32 {
    screen_size().1 - BAR_HEIGHT
}
/// The bar at the top, which stays; the list scrolls beneath it.
pub const BAR: u32 = 112;
pub const BACK: Rect = Rect::new(24, STATUS_HEIGHT, 64, 64);
/// The box typed into, in the bar.
const FIELD: Rect = Rect::new(120, STATUS_HEIGHT, 576, 64);
/// Where the system's keyboard begins.
fn keyboard_top() -> u32 {
    view_height() - rd_ui::keyboard::HEIGHT
}
/// Left and right of the list.
const MARGIN: u32 = 24;
fn view_width() -> u32 {
    screen_size().0 - 2 * MARGIN
}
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
    /// What the box in the bar shows, if the page is typed into: what has been typed, and
    /// what to say before anything has.
    pub query: Option<(&'a str, &'a str)>,
}

impl Frame<'_> {
    /// Where the list ends.
    pub fn bottom(&self) -> u32 {
        if self.query.is_some() {
            keyboard_top()
        } else {
            view_height()
        }
    }

    /// How far the list can be scrolled.
    pub fn most(&self) -> u32 {
        height(self.placed).saturating_sub(self.bottom() - BAR)
    }

    pub fn draw(&self, canvas: &mut Canvas, fonts: &Fonts, theme: Theme, drawn: &mut Drawn) {
        let colours = Colours::of(theme);
        let bottom = self.bottom();
        canvas.fill(
            Rect::new(0, 0, screen_size().0, view_height()),
            colours.page,
        );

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
            canvas.round(BACK, 32.0, colours.card, 255);
            canvas.chevron_left(BACK, theme.text);
        }
        if let Some((query, hint)) = self.query {
            canvas.round(FIELD, 32.0, colours.card, 255);
            let (text, colour) = if query.is_empty() {
                (hint, theme.muted)
            } else {
                (query, theme.text)
            };
            let text = fit(&fonts.regular, text, 32.0, FIELD.width - 64);
            canvas.text(
                &fonts.regular,
                &text,
                FIELD.x + 32,
                FIELD.y + 14,
                32.0,
                colour,
            );
        } else if self.scroll > 80 {
            // The large title has gone under the bar.
            let title = fit(&fonts.semibold, self.title, 34.0, 520);
            canvas.text(&fonts.semibold, &title, 112, BACK.y + 12, 34.0, theme.text);
        }
    }
}
