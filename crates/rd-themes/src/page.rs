//! The pages of the store: its tabs, what this device has, and one thing looked at closely.

use crate::app::{Filter, Message, Reach, Tab, ThemeApp, Themes, What, shown};
use crate::art::{self, banner, centred};
use crate::catalogue::{Entry, Source};
use rd_sdk::Rect;
use rd_sdk::design::{Drawing, Height, Icon, Item, Page, Tone, dialog, item, menu};
use rd_ui::Typeface;
use rd_ui::theme::{HomeStyle, Theme};
use std::hash::{DefaultHasher, Hash, Hasher};

fn key(parts: impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    parts.hash(&mut hasher);
    hasher.finish()
}

/// How a card shows what it offers.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Picture {
    Home,
    Wallpaper,
    Icons,
    Font,
}

/// One thing on the shelf.
#[derive(Clone)]
struct Card {
    what: What,
    title: String,
    look: Theme,
    picture: Picture,
    /// A word about it, such as that it is in use.
    note: &'static str,
}

fn card(themes: &Themes, what: What, title: &str, picture: Picture) -> Option<Card> {
    let now = themes.now();
    let look = themes.shelf.look(&what, now)?;
    let note = match themes.shelf.source(&what) {
        _ if look == now => "In use",
        Some(Source::Store) => "Free",
        Some(Source::Saved) => "Downloaded",
        Some(Source::Package(_)) => "From an app",
        _ => "",
    };
    Some(Card {
        what,
        title: title.to_owned(),
        look,
        picture,
        note,
    })
}

/// A card `height` units tall: the picture with its name under it.
fn drawn(themes: &Themes, item: Card, height: u32) -> Drawing<Message> {
    let pictures = themes.pictures.clone();
    let now = themes.now();
    let what = item.what.clone();
    let hash = key((
        item.look.value(),
        now.value(),
        &item.title,
        item.note,
        item.picture,
        height,
        themes.pictures.turn(),
    ));
    Drawing::new(Height::Units(height), move |mut paint| {
        let units = paint.units;
        let area = paint.area;
        let room = area.height.saturating_sub(units.px(50));
        // A screen is twice as tall as it is wide.
        let width = area.width.min(room / 2);
        let height = match item.picture {
            Picture::Icons | Picture::Font => room.min(area.width),
            _ => width * 2,
        };
        let width = match item.picture {
            Picture::Icons | Picture::Font => height,
            _ => width,
        };
        let frame = Rect::new((area.width - width) / 2, units.px(3), width, height);
        let radius = units.px(18) as f32;
        if item.look == now {
            let ring = units.px(3);
            let around = Rect::new(
                frame.x.saturating_sub(ring),
                frame.y.saturating_sub(ring),
                frame.width + 2 * ring,
                frame.height + 2 * ring,
            );
            paint
                .canvas
                .round(around, radius + ring as f32, now.accent, 255);
        }
        match item.picture {
            Picture::Home => {
                let small = pictures.home(paint.fonts, item.look, width, height);
                paint.canvas.rounded(&small, frame, radius);
            }
            Picture::Wallpaper => {
                let small = art::wallpaper(&item.look, width, height);
                paint.canvas.rounded(&small, frame, radius);
            }
            Picture::Icons => art::icons(&mut paint, &item.look, frame),
            Picture::Font => {
                if let Some(fonts) = pictures.face(item.look.font) {
                    art::specimen(&mut paint, &fonts, &item.look, frame);
                }
            }
        }
        let under = frame.y + frame.height + units.px(6);
        let across = Rect::new(0, 0, area.width, area.height);
        centred(&mut paint, across, under, &item.title, 26.0, now.text);
        let tone = if item.note == "In use" {
            now.accent
        } else {
            now.muted
        };
        centred(
            &mut paint,
            across,
            under + units.px(20),
            item.note,
            20.0,
            tone,
        );
    })
    .key(hash)
    .tap(move |_| Message::Open(what.clone()))
}

/// Cards side by side, `columns` to a row.
fn grid(
    mut page: Page<Message>,
    themes: &Themes,
    cards: Vec<Card>,
    columns: usize,
    height: u32,
) -> Page<Message> {
    for chunk in cards.chunks(columns) {
        page = page.row(|mut row| {
            for item in chunk {
                row = row.drawing(drawn(themes, item.clone(), height));
            }
            for _ in chunk.len()..columns {
                row = row.space(Height::Units(1));
            }
            row
        });
    }
    page
}

/// A [`grid`], saying so if there is nothing for it.
fn found(
    page: Page<Message>,
    themes: &Themes,
    cards: Vec<Card>,
    columns: usize,
    height: u32,
) -> Page<Message> {
    if cards.is_empty() {
        page.empty("Nothing here", "Try another word or filter")
    } else {
        grid(page, themes, cards, columns, height)
    }
}

/// The themes that pass the filter and the search, with `picture` showing each.
fn offered(themes: &Themes, filter: Filter, picture: Picture) -> Vec<Card> {
    let shelf = &themes.shelf;
    shelf
        .themes
        .iter()
        .filter(|e| shown(e, &shelf.offered, filter, &themes.query))
        .filter_map(|e| {
            let what = match picture {
                Picture::Wallpaper => What::Wallpaper(e.id.clone()),
                _ => What::Theme(e.id.clone()),
            };
            card(themes, what, &e.name, picture)
        })
        .collect()
}

/// Three looks to paint a banner with: the editor's choices, or else what is here.
fn lead(themes: &Themes, turn: usize) -> [Theme; 3] {
    let shelf = &themes.shelf;
    let mut looks: Vec<Theme> = shelf
        .featured
        .iter()
        .filter_map(|id| shelf.theme(id))
        .chain(&shelf.themes)
        .map(|e| e.look)
        // Posters have white words on them.
        .filter(|look| !look.is_light())
        .collect();
    if !looks.is_empty() {
        let by = turn % looks.len();
        looks.rotate_left(by);
    }
    [0, 1, 2].map(|at| looks.get(at).copied().unwrap_or(rd_ui::theme::DARK))
}

fn poster(
    themes: &Themes,
    turn: usize,
    words: [&'static str; 2],
    line: &'static str,
    go: Tab,
) -> Drawing<Message> {
    let looks = lead(themes, turn);
    let hash = key((words, line, looks.map(|l| l.value())));
    Drawing::new(Height::Units(136), move |mut paint| {
        banner(&mut paint, words, line, looks);
    })
    .key(hash)
    .tap(move |_| Message::Tab(go))
}

/// Round shortcuts into the themes.
fn shortcuts(themes: &Themes) -> Drawing<Message> {
    const PLACES: [(&str, Filter); 4] = [
        ("New", Filter::New),
        ("Dark", Filter::Dark),
        ("Light", Filter::Light),
        ("All", Filter::All),
    ];
    let now = themes.now();
    let looks = lead(themes, 0);
    let hash = key((now.value(), looks.map(|l| l.value())));
    Drawing::new(Height::Units(92), move |mut paint| {
        let units = paint.units;
        let each = paint.area.width / 4;
        let fills = [
            (looks[0].accent, looks[0].warm),
            (0x3A_3F55, 0x0C_0D14),
            (0xFF_F3E0, 0xF2_B98A),
            (looks[1].accent, looks[1].cool),
        ];
        for ((at, (name, _)), (top, bottom)) in (0..).zip(PLACES).zip(fills) {
            let slot = Rect::new(at * each, 0, each, paint.area.height);
            let side = units.px(52);
            let disc = Rect::new(slot.x + (each - side) / 2, units.px(4), side, side);
            paint.canvas.shaded(disc, side as f32 / 2.0, top, bottom);
            let under = units.px(64);
            match at {
                0 => paint.icon(disc, units.px(24), Icon::Add, 0xFF_FFFF),
                1 => {
                    // A crescent moon.
                    let (x, y) = (disc.x + side / 2, disc.y + side / 2);
                    paint.canvas.circle(x, y, units.px(12), 0xFF_FFFF);
                    paint
                        .canvas
                        .circle(x + units.px(6), y - units.px(5), units.px(11), 0x24_283A);
                }
                2 => {
                    let (x, y) = (disc.x + side / 2, disc.y + side / 2);
                    paint.canvas.circle(x, y, units.px(10), 0xC2_5A18);
                    let far = units.px(17) as f32;
                    for ray in 0u8..8 {
                        let (sin, cos) = (f32::from(ray) * std::f32::consts::FRAC_PI_4).sin_cos();
                        let at = |from: u32, by: f32| (from as f32 + by * far) as u32;
                        paint
                            .canvas
                            .circle(at(x, sin), at(y, cos), units.px(2), 0xC2_5A18);
                    }
                }
                _ => paint.icon(disc, units.px(24), Icon::Menu, 0xFF_FFFF),
            }
            centred(&mut paint, slot, under, name, 22.0, now.text);
        }
    })
    .key(hash)
    .tap(|at| {
        let place = (at.x.max(0) as u32 * 4 / at.width.max(1)).min(3);
        Message::Filter(PLACES[place as usize].1)
    })
}

/// A heading with a way to all of it at its right.
fn heading(themes: &Themes, text: &'static str) -> Drawing<Message> {
    let now = themes.now();
    Drawing::new(Height::Units(34), move |paint| {
        let units = paint.units;
        let top = units.px(6);
        let font = &paint.fonts.semibold;
        paint
            .canvas
            .text(font, text, 0, top, units.text(32.0), now.text);
        let small = &paint.fonts.regular;
        let size = units.text(24.0);
        let left = paint.area.width.saturating_sub(small.width("More >", size));
        paint
            .canvas
            .text(small, "More >", left, top + units.px(3), size, now.muted);
    })
    .key(key((text, now.value())))
    .tap(|_| Message::Filter(Filter::All))
}

fn store_word(page: Page<Message>, reach: &Reach) -> Page<Message> {
    match reach {
        Reach::Asking => page.note("Looking for new themes..."),
        Reach::Failed => {
            page.note("The store is out of reach.")
                .button("Try again", Message::Retry, Tone::Quiet)
        }
        Reach::None | Reach::Reached => page,
    }
}

/// A theme app of the store: tapping gets it, or asks about removing it.
fn app_row(themes: &Themes, found: &ThemeApp) -> Item<Message> {
    let id = found.app.id.clone();
    let (value, message) = if themes.fetching.as_ref() == Some(&id) {
        ("Getting...", Message::Dismiss)
    } else if found.installed {
        ("Installed", Message::AskUninstall(id))
    } else {
        ("Get", Message::Install(id))
    };
    item(found.app.name.clone())
        .detail(found.app.about.clone())
        .value(value)
        .tap(message)
}

fn featured(page: Page<Message>, themes: &Themes) -> Page<Message> {
    let page = page
        .drawing(poster(
            themes,
            0,
            ["NEW", "THEMES"],
            "Free in the store",
            Tab::Themes,
        ))
        .drawing(shortcuts(themes))
        .drawing(heading(themes, "Editor's choices"));
    let shelf = &themes.shelf;
    let mut choices: Vec<&Entry> = shelf
        .featured
        .iter()
        .filter_map(|id| shelf.theme(id))
        .collect();
    // Without the store, what is here.
    if choices.is_empty() {
        choices = shelf.themes.iter().collect();
    }
    let cards = choices
        .into_iter()
        .take(3)
        .filter_map(|e| card(themes, What::Theme(e.id.clone()), &e.name, Picture::Home))
        .collect();
    let page = grid(page, themes, cards, 3, 252);
    let apps: Vec<_> = shelf.apps.iter().map(|a| app_row(themes, a)).collect();
    let page = if apps.is_empty() {
        page
    } else {
        page.section("Theme apps", apps)
    };
    store_word(page, &themes.reach)
}

fn all_themes(page: Page<Message>, themes: &Themes) -> Page<Message> {
    let chips = [
        ("All", Filter::All),
        ("New", Filter::New),
        ("Dark", Filter::Dark),
        ("Light", Filter::Light),
    ]
    .map(|(name, filter)| {
        (
            name.to_owned(),
            themes.filter == filter,
            Message::Filter(filter),
        )
    });
    let page = page
        .drawing(poster(
            themes,
            1,
            ["FREE", "THEMES"],
            "Download and apply",
            Tab::Themes,
        ))
        .chips(chips);
    let cards = offered(themes, themes.filter, Picture::Home);
    let page = found(page, themes, cards, 2, 368);
    store_word(page, &themes.reach)
}

fn wallpapers(page: Page<Message>, themes: &Themes) -> Page<Message> {
    let page = page.drawing(poster(
        themes,
        2,
        ["COLOUR", "STORIES"],
        "Wallpapers and their colours",
        Tab::Wallpapers,
    ));
    let cards = offered(themes, Filter::All, Picture::Wallpaper);
    store_word(found(page, themes, cards, 2, 368), &themes.reach)
}

fn icon_sets(page: Page<Message>, themes: &Themes) -> Page<Message> {
    let page = page.drawing(poster(
        themes,
        3,
        ["ICON", "SETS"],
        "A new face for every app",
        Tab::Icons,
    ));
    let query = themes.query.to_lowercase();
    let cards = themes
        .shelf
        .icons
        .iter()
        .map(|i| i.pack)
        .filter(|p| p.title().to_lowercase().contains(&query))
        .filter_map(|p| card(themes, What::Icons(p), p.title(), Picture::Icons))
        .collect();
    found(page, themes, cards, 2, 208)
}

fn typefaces(page: Page<Message>, themes: &Themes) -> Page<Message> {
    let page = page.drawing(poster(
        themes,
        5,
        ["TYPE", "FACES"],
        "Another voice for every word",
        Tab::Fonts,
    ));
    let query = themes.query.to_lowercase();
    let cards = Typeface::ALL
        .iter()
        .filter(|f| f.title().to_lowercase().contains(&query))
        .filter_map(|&f| card(themes, What::Font(f), f.title(), Picture::Font))
        .collect();
    found(page, themes, cards, 2, 208)
}

fn home_styles(page: Page<Message>, themes: &Themes) -> Page<Message> {
    let page = page.drawing(poster(
        themes,
        4,
        ["HOME", "SCREENS"],
        "Five ways to lay it out",
        Tab::Home,
    ));
    let cards = HomeStyle::ALL
        .iter()
        .filter(|s| {
            s.title()
                .to_lowercase()
                .contains(&themes.query.to_lowercase())
        })
        .filter_map(|&s| card(themes, What::Home(s), s.title(), Picture::Home))
        .collect();
    found(page, themes, cards, 2, 368)
}

/// The store or what is here, along the bottom.
fn places(page: Page<Message>, mine: bool) -> Page<Message> {
    page.nav_symbols(
        usize::from(mine),
        [
            (Icon::Globe, "Store", Message::Mine(false)),
            (Icon::Folder, "Mine", Message::Mine(true)),
        ],
    )
}

const TABS: [(&str, Tab); 6] = [
    ("Featured", Tab::Featured),
    ("Themes", Tab::Themes),
    ("Wallpapers", Tab::Wallpapers),
    ("Icons", Tab::Icons),
    ("Fonts", Tab::Fonts),
    ("Home", Tab::Home),
];

/// Where the tab at `at` begins and ends across `width`: longer names have more room.
fn span(at: usize, width: u32) -> (u32, u32) {
    let weight = |(name, _): &(&str, Tab)| name.len() as u32 + 2;
    let all: u32 = TABS.iter().map(weight).sum();
    let before: u32 = TABS.iter().take(at).map(weight).sum();
    let start = width * before / all;
    let end = width * (before + weight(&TABS[at])) / all;
    (start, end)
}

/// The tabs, as names with a line under the one shown.
fn tabs(themes: &Themes) -> Drawing<Message> {
    let now = themes.now();
    let chosen = themes.tab;
    Drawing::new(Height::Units(42), move |mut paint| {
        let units = paint.units;
        for (at, (name, tab)) in TABS.iter().enumerate() {
            let (start, end) = span(at, paint.area.width);
            let slot = Rect::new(start, 0, end - start, paint.area.height);
            let (tone, size) = if *tab == chosen {
                (now.text, 27.0)
            } else {
                (now.muted, 25.0)
            };
            centred(&mut paint, slot, units.px(10), name, size, tone);
            if *tab == chosen {
                let width = units.px(24);
                let line = Rect::new(
                    start + (slot.width.saturating_sub(width)) / 2,
                    units.px(32),
                    width,
                    units.px(4),
                );
                paint
                    .canvas
                    .round(line, units.px(2) as f32, now.accent, 255);
            }
        }
    })
    .key(key((chosen as u8, now.value())))
    .tap(|at| {
        let x = at.x.max(0) as u32;
        let found = (0..TABS.len()).find(|&i| x < span(i, at.width).1);
        Message::Tab(TABS[found.unwrap_or(TABS.len() - 1)].1)
    })
}

fn store(themes: &Themes) -> Page<Message> {
    // No title: the search and the tabs head the store.
    let page = Page::new("")
        .key(format!("store {}", themes.tab as u8))
        .search(&themes.query, Message::Search)
        .drawing(tabs(themes));
    // A search looks through everything of the tab, without the posters.
    let page = match themes.tab {
        Tab::Featured if themes.query.is_empty() => featured(page, themes),
        Tab::Featured => grid(
            page,
            themes,
            offered(themes, Filter::All, Picture::Home),
            2,
            368,
        ),
        Tab::Themes => all_themes(page, themes),
        Tab::Wallpapers => wallpapers(page, themes),
        Tab::Icons => icon_sets(page, themes),
        Tab::Fonts => typefaces(page, themes),
        Tab::Home => home_styles(page, themes),
    };
    places(page, false)
}

/// What this device has.
fn mine(themes: &Themes) -> Page<Message> {
    let now = themes.now();
    let mut page = Page::new("Mine");
    let waiting: Vec<_> = themes
        .shelf
        .waiting
        .iter()
        .map(|found| {
            let detail = match &found.checked {
                Ok(_) => "Tap to import".to_owned(),
                Err(why) => why.clone(),
            };
            item(format!("{}.rdtheme", found.id))
                .detail(detail)
                .tap(Message::Import(found.id.clone()))
        })
        .collect();
    if !waiting.is_empty() {
        page = page.section("Files to import", waiting);
    }
    let page = page.header("Colours").segmented(
        usize::from(now.is_light()),
        [
            ("Dark", Message::Light(false)),
            ("Light", Message::Light(true)),
        ],
    );
    let cards = themes
        .shelf
        .themes
        .iter()
        .filter(|e| e.source != Source::Store)
        .filter_map(|e| card(themes, What::Theme(e.id.clone()), &e.name, Picture::Home))
        .collect();
    places(
        grid(page.header("On this device"), themes, cards, 2, 368),
        true,
    )
}

/// One thing, large, and what can be done with it.
fn detail(themes: &Themes, what: &What) -> Option<Page<Message>> {
    let now = themes.now();
    let entry = match what {
        What::Theme(id) | What::Wallpaper(id) => themes.shelf.theme(id),
        _ => None,
    };
    let (title, about) = match what {
        What::Theme(_) => {
            let entry = entry?;
            (
                entry.name.clone(),
                format!("{} by {}", entry.about, entry.author),
            )
        }
        What::Wallpaper(_) => (entry?.name.clone(), "Wallpaper and colours only".to_owned()),
        What::Icons(pack) => (
            pack.title().to_owned(),
            format!("Icons by {}", pack.author()),
        ),
        What::Home(style) => (style.title().to_owned(), "Home screen only".to_owned()),
        What::Font(face) => (face.title().to_owned(), "Font only".to_owned()),
    };
    let look = themes.shelf.look(what, now)?;
    let pictures = themes.pictures.clone();
    let wallpaper = matches!(what, What::Wallpaper(_));
    let picture = Drawing::new(Height::Fill, move |paint| {
        let room = paint.area;
        let height = room.height.saturating_sub(paint.units.px(16));
        let width = (height / 2).min(room.width);
        let height = width * 2;
        let frame = Rect::new(
            (room.width - width) / 2,
            room.height.saturating_sub(height) / 2,
            width,
            height,
        );
        let radius = paint.units.px(24) as f32;
        paint.canvas.shadow(frame, radius, paint.units.px(12), 120);
        if wallpaper {
            let small = art::wallpaper(&look, width, height);
            paint.canvas.rounded(&small, frame, radius);
        } else {
            let small = pictures.home(paint.fonts, look, width, height);
            paint.canvas.rounded(&small, frame, radius);
        }
    })
    .key(key((look.value(), wallpaper, themes.pictures.turn())));
    let source = themes.shelf.source(what);
    let store_only = source == Some(&Source::Store);
    let mut page = Page::new(title).close(Message::Close);
    if source == Some(&Source::Saved) {
        page = page.danger("Remove", Message::Remove);
    }
    let page = page.drawing(picture).note(about);
    Some(if store_only {
        page.button("Download", Message::Download, Tone::Usual)
    } else if look == now {
        page.button("In use", Message::Close, Tone::Quiet)
    } else {
        page.button("Apply", Message::Apply, Tone::Usual)
    })
}

pub fn page(themes: &Themes) -> Page<Message> {
    let open = themes.open.as_ref().and_then(|what| detail(themes, what));
    let page = match open {
        Some(page) => page,
        None if themes.mine => mine(themes),
        None => store(themes),
    };
    let notice = themes.notice.as_ref().map(|(text, about)| match about {
        Some(id) => dialog(
            "Theme app",
            text.clone(),
            ("Keep", Message::Dismiss),
            ("Remove", Message::Uninstall(id.clone()), Tone::Danger),
        ),
        None => menu("Theme Store", ("OK", Message::Dismiss)).text(text.clone()),
    });
    page.dialog(notice)
}
