//! What is around the page: the address above it, and the buttons below.

use super::icons::{self, Icon};
use super::menu;
use super::text::fitted;
use super::{BOTTOM, TOP};
use crate::address;
use crate::browser::{Browser, Mode};
use rd_sdk::{Rect, Screen, WIDTH};
use rd_ui::Ink;

const ADDRESS: Rect = Rect::new(24, 56, 584, 76);
/// The address while it is typed in, when the three dots make way for it.
const FIELD: Rect = Rect::new(24, 56, 672, 76);
/// The reload button, at the right end of the address.
const RELOAD: Rect = Rect::new(532, 56, 76, 76);
/// The buttons along the bottom, and the rounded bar they stand on.
const BAR: Rect = Rect::new(24, BOTTOM + 4, 672, 96);
const BACK: Rect = Rect::new(24, BOTTOM, 168, 104);
const FORWARD: Rect = Rect::new(192, BOTTOM, 168, 104);
const HOME: Rect = Rect::new(360, BOTTOM, 168, 104);
const TABS: Rect = Rect::new(528, BOTTOM, 168, 104);

const HINT: &str = "Search or type a page";

#[derive(Clone, Copy)]
pub enum Control {
    Back,
    Forward,
    Home,
    Tabs,
    Reload,
    Address,
    Menu,
}

/// What is at a point. The reload button is within the address, so comes first.
pub fn hit(x: i32, y: i32) -> Option<Control> {
    [
        (BACK, Control::Back),
        (FORWARD, Control::Forward),
        (HOME, Control::Home),
        (TABS, Control::Tabs),
        (RELOAD, Control::Reload),
        (ADDRESS, Control::Address),
        (menu::DOTS, Control::Menu),
    ]
    .into_iter()
    .find_map(|(area, control)| area.contains(x, y).then_some(control))
}

pub fn draw(browser: &Browser, screen: &mut Screen, ink: &mut Ink) {
    let theme = screen.theme;
    screen.canvas.fill(Rect::new(0, 0, WIDTH, TOP), theme.top);
    screen
        .canvas
        .fill(Rect::new(0, BOTTOM, WIDTH, 104), theme.bottom);
    screen.canvas.round(BAR, 48.0, theme.card, theme.card_alpha);
    draw_address(browser, screen, ink);
    if browser.view.loading {
        screen
            .canvas
            .fill(Rect::new(0, TOP - 6, WIDTH * 2 / 3, 6), theme.accent);
    }
    draw_buttons(browser, screen, ink);
}

/// What the address shows while it is not being typed in.
fn name(browser: &Browser) -> String {
    if browser.at_start() {
        String::new()
    } else if address::is_web(&browser.view.url) {
        address::host(&browser.view.url)
    } else {
        browser.view.title.clone()
    }
}

fn draw_address(browser: &Browser, screen: &mut Screen, ink: &mut Ink) {
    if browser.mode == Mode::Typing {
        screen.field(FIELD, &browser.typed, HINT, true);
        return;
    }
    let theme = screen.theme;
    screen.card(ADDRESS);
    let font = &screen.fonts.regular;
    let name = name(browser);
    let (name, colour) = if name.is_empty() {
        (HINT.to_owned(), theme.muted)
    } else {
        (fitted(font, &name, 30.0, 420), theme.text)
    };
    let x = ADDRESS.x + (ADDRESS.width - font.width(&name, 30.0)) / 2;
    screen.canvas.text(font, &name, x, 76, 30.0, colour);
    // While a page loads the cross only shows that it does.
    let icon: Icon = if browser.view.loading {
        icons::CROSS
    } else {
        icons::RELOAD
    };
    icons::draw(screen.canvas, ink, RELOAD, icon, theme.text);
    menu::draw_dots(screen);
}

fn draw_buttons(browser: &Browser, screen: &mut Screen, ink: &mut Ink) {
    let theme = screen.theme;
    let colour = |on: bool| if on { theme.text } else { theme.muted };
    let view = &browser.view;
    icons::draw(screen.canvas, ink, BACK, icons::LEFT, colour(view.back));
    icons::draw(
        screen.canvas,
        ink,
        FORWARD,
        icons::RIGHT,
        colour(view.forward),
    );
    icons::draw(screen.canvas, ink, HOME, icons::HOUSE, theme.text);

    // The number of tabs, in a square.
    let square = Rect::new(TABS.x + 62, TABS.y + 30, 44, 44);
    screen.canvas.round(square, 12.0, theme.text, 255);
    let inner = Rect::new(square.x + 4, square.y + 4, 36, 36);
    screen.canvas.round(inner, 9.0, theme.bottom, 255);
    screen
        .canvas
        .round(inner, 9.0, theme.card, theme.card_alpha);
    let count = view.tabs.to_string();
    let font = &screen.fonts.semibold;
    let x = square.x + (44 - font.width(&count, 24.0)) / 2;
    screen
        .canvas
        .text(font, &count, x, square.y + 8, 24.0, theme.text);
}
