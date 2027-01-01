//! The list of tabs: a card for each, two to a row, and a button for another.

use super::BOTTOM;
use super::icons;
use super::menu;
use super::text::fitted;
use crate::browser::Browser;
use crate::engine::THUMBNAIL;
use rd_sdk::{Rect, Screen};
use rd_ui::Ink;

/// How many tabs there is room to show.
const MOST: usize = 4;
const NEW_TAB: Rect = Rect::new(160, 1240, 400, 96);
/// The height of a card above its picture, where the title is.
const HEADING: u32 = 48;
/// How round a card's corners are.
const CORNER: u32 = 24;

pub enum Choice {
    Show(usize),
    Close(usize),
    New,
}

/// Where a tab's card is.
fn card(at: usize) -> Rect {
    let (column, row) = (at as u32 % 2, at as u32 / 2);
    let (width, height) = (THUMBNAIL.0, THUMBNAIL.1 + HEADING);
    Rect::new(32 + column * 344, 144 + row * 546, width, height)
}

/// What is at a point, when there are `tabs` of them.
pub fn hit(x: i32, y: i32, tabs: usize) -> Option<Choice> {
    if let Some(at) = (0..tabs.min(MOST)).find(|&at| card(at).contains(x, y)) {
        let area = card(at);
        let close = Rect::new(area.x + area.width - 64, area.y, 64, 56);
        return Some(if close.contains(x, y) {
            Choice::Close(at)
        } else {
            Choice::Show(at)
        });
    }
    (tabs < MOST && NEW_TAB.contains(x, y)).then_some(Choice::New)
}

pub fn draw(browser: &Browser, screen: &mut Screen, ink: &mut Ink) {
    let theme = screen.theme;
    screen.canvas.gradient(theme.top, theme.bottom);
    screen.title("Tabs");
    menu::draw_dots(screen);
    for at in 0..browser.view.tabs.min(MOST) {
        draw_card(browser, screen, ink, at);
    }
    if browser.view.tabs < MOST {
        screen.button(NEW_TAB, "New tab");
    }
}

fn draw_card(browser: &Browser, screen: &mut Screen, ink: &mut Ink, at: usize) {
    let theme = screen.theme;
    let area = card(at);
    if at == browser.view.front {
        let edge = Rect::new(area.x - 4, area.y - 4, area.width + 8, area.height + 8);
        screen.canvas.round(edge, 28.0, theme.accent, 255);
        screen.canvas.round(area, CORNER as f32, theme.top, 255);
    } else {
        screen.card(area);
    }
    let engine = browser.engine.as_ref();
    if let Some((title, picture)) = engine.and_then(|engine| engine.borrow().thumbnail(at)) {
        match picture {
            // Stopping short of the card's rounded corners.
            Some(picture) => screen.canvas.blit(
                &picture,
                area.x,
                (area.y + HEADING) as i32,
                0,
                (area.y + area.height - CORNER).min(BOTTOM),
            ),
            None => screen.canvas.monogram(
                (area.x + area.width / 2, area.y + area.height / 2),
                theme.text,
                theme.accent,
            ),
        }
        let font = &screen.fonts.semibold;
        let title = fitted(font, &title, 22.0, area.width - 72);
        screen
            .canvas
            .text(font, &title, area.x + 16, area.y + 12, 22.0, theme.text);
    }
    let close = Rect::new(area.x + area.width - 48, area.y, 48, 48);
    icons::draw(screen.canvas, ink, close, icons::CROSS, theme.text);
}
