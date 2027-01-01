//! What is on the screen. Each part draws itself and says what a tap on it means.

pub mod chrome;
mod icons;
pub mod menu;
pub mod start;
pub mod tabs;
mod text;

use crate::browser::{Browser, Mode};
use crate::engine::PAGE;
use rd_sdk::{HEIGHT, Rect, Screen, WIDTH};
use rd_ui::Ink;

/// Where the page begins, below the status bar and the address.
pub const TOP: u32 = 144;
/// Where it ends and the buttons begin.
pub const BOTTOM: u32 = TOP + PAGE.1;
const PAGE_AREA: Rect = Rect::new(0, TOP, WIDTH, PAGE.1);

/// Whether a height on the screen is within the page.
pub fn in_page(y: i32) -> bool {
    (TOP..BOTTOM).contains(&(y as u32))
}

pub fn draw(browser: &Browser, screen: &mut Screen) {
    // One mask for all the lines: it is as large as the screen.
    let mut ink = Ink::new(WIDTH, HEIGHT);
    if matches!(browser.mode, Mode::Tabs | Mode::TabsMenu) {
        tabs::draw(browser, screen, &mut ink);
    } else {
        draw_page(browser, screen, &mut ink);
        chrome::draw(browser, screen, &mut ink);
    }
    if matches!(browser.mode, Mode::Menu | Mode::TabsMenu) {
        menu::draw(browser, screen);
    }
}

/// The page, the start page, or why there is neither.
fn draw_page(browser: &Browser, screen: &mut Screen, ink: &mut Ink) {
    let theme = screen.theme;
    match &browser.engine {
        Some(_) if browser.at_start() => start::draw(screen, browser.history.sites(), ink),
        Some(engine) => {
            let picture = engine.borrow().picture();
            screen.canvas.blit(&picture, 0, TOP as i32, TOP, BOTTOM);
        }
        None => {
            screen.canvas.fill(PAGE_AREA, theme.bottom);
            screen.centred(browser.failed.unwrap_or("Starting…"), 640, 30.0);
        }
    }
}
