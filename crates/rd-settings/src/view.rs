//! A page of Settings, made from what its section lists. How it looks and where things go is the
//! design system's business.

use rd_sdk::design::{Art, Glyph, Item, Page, item};
use rd_settings_kit::{Action, Control, Icon, Row, Section};

/// What can be chosen on a page.
#[derive(Debug, Clone, PartialEq)]
pub enum Msg {
    Back,
    Search,
    Act(Action),
    /// A box was touched; the program takes what is typed itself.
    Typed,
}

/// What a page has besides its sections.
pub struct Shown<'a> {
    pub title: &'a str,
    pub back: bool,
    /// Whether it starts with what opens search.
    pub search: bool,
    /// The box typed into, if it has one: what it shows and what it says before anything is.
    pub field: Option<(&'a str, &'a str)>,
}

fn art(icon: Icon) -> Option<Art> {
    let symbol = |glyph: Glyph, colour| Some(Art::Symbol(glyph, colour));
    match icon {
        Icon::None => None,
        Icon::Network => symbol(Glyph::Network, Glyph::Network.colour()),
        Icon::Apps => symbol(Glyph::Packages, 0x2F_9E6B),
        Icon::Privacy => symbol(Glyph::Vault, Glyph::Vault.colour()),
        Icon::Storage => symbol(Glyph::Files, 0xC2_417A),
        Icon::Display => symbol(Glyph::Weather, 0xD9_5B35),
        Icon::Time => symbol(Glyph::Clock, Glyph::Clock.colour()),
        Icon::About => symbol(Glyph::Info, 0x6A_6478),
        Icon::Battery => symbol(Glyph::Tally, 0x2F_9E6B),
        Icon::Sensors => symbol(Glyph::Maps, Glyph::Maps.colour()),
        Icon::App(app) => Some(Art::App(app)),
    }
}

fn row(row: Row) -> Item<Msg> {
    let mut shown = item(row.title).detail(row.subtitle);
    if let Some(picture) = art(row.icon) {
        shown = shown.art(picture);
    }
    if let Some((used, total)) = row.bar {
        let done = u128::from(used) * 1000 / u128::from(total.max(1));
        shown = shown.progress(done.min(1000) as u32);
    }
    let Some(action) = row.action else {
        return shown;
    };
    let message = Msg::Act(action);
    match row.control {
        Control::None => shown.tap(message),
        Control::Radio(on) => shown.radio(on, message),
        Control::Switch(on) => shown.switch(on, message),
    }
}

pub fn page(shown: &Shown, sections: Vec<Section>) -> Page<Msg> {
    let mut page = Page::new(shown.title);
    if shown.back {
        page = page.back(Msg::Back);
    }
    if let Some((value, hint)) = shown.field {
        page = page.input(value, hint, |_| Msg::Typed);
    }
    if shown.search {
        page = page.item(item("Search settings").tap(Msg::Search)).gap();
    }
    for section in sections {
        if section.header.is_empty() {
            page = page.items(section.rows.into_iter().map(row)).gap();
        } else {
            page = page
                .header(section.header)
                .items(section.rows.into_iter().map(row));
        }
    }
    page
}
