//! The short list the three dots drop from the top right.

use super::text::fitted;
use crate::address;
use crate::browser::{Browser, Mode};
use rd_sdk::{Rect, Screen, WIDTH};

/// The three dots, at the top right.
pub const DOTS: Rect = Rect::new(616, 56, 80, 76);
const LEFT: u32 = WIDTH - 424;
const TOP: u32 = 140;
const ROW: u32 = 96;
/// The space above the first row and below the last.
const EDGE: u32 = 8;

#[derive(Clone, Copy)]
pub enum Item {
    NewTab,
    Reload,
    CopyLink,
    ClearRecent,
    CloseAll,
}

impl Item {
    fn label(self) -> &'static str {
        match self {
            Self::NewTab => "New tab",
            Self::Reload => "Reload",
            Self::CopyLink => "Copy link",
            Self::ClearRecent => "Clear recent sites",
            Self::CloseAll => "Close all tabs",
        }
    }
}

/// What the list offers now: only what would do something.
fn items(browser: &Browser) -> Vec<Item> {
    if browser.mode == Mode::TabsMenu {
        return vec![Item::CloseAll];
    }
    let mut items = vec![Item::NewTab];
    if !browser.at_start() {
        items.push(Item::Reload);
    }
    if address::is_web(&browser.view.url) && !browser.at_start() {
        items.push(Item::CopyLink);
    }
    if !browser.history.sites().is_empty() {
        items.push(Item::ClearRecent);
    }
    items
}

fn row(at: usize) -> Rect {
    Rect::new(LEFT, TOP + EDGE + at as u32 * ROW, 400, ROW)
}

/// The row at a point, if there is one.
pub fn hit(x: i32, y: i32, browser: &Browser) -> Option<Item> {
    let items = items(browser);
    let at = (0..items.len()).find(|&at| row(at).contains(x, y))?;
    Some(items[at])
}

/// The three dots themselves.
pub fn draw_dots(screen: &mut Screen) {
    let x = DOTS.x + DOTS.width / 2;
    for below in [22, 38, 54] {
        screen
            .canvas
            .circle(x, DOTS.y + below, 5, screen.theme.text);
    }
}

pub fn draw(browser: &Browser, screen: &mut Screen) {
    let theme = screen.theme;
    let items = items(browser);
    let height = items.len() as u32 * ROW + 2 * EDGE;
    let area = Rect::new(LEFT, TOP, 400, height);
    // Solid underneath, as a card may let the page show through.
    screen.canvas.round(area, 48.0, theme.top, 255);
    screen
        .canvas
        .round(area, 48.0, theme.card, theme.card_alpha);
    let font = &screen.fonts.regular;
    for (at, item) in items.into_iter().enumerate() {
        let label = fitted(font, item.label(), 30.0, 336);
        screen
            .canvas
            .text(font, &label, LEFT + 40, row(at).y + 30, 30.0, theme.text);
    }
}
