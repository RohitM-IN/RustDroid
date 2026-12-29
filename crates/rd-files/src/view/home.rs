//! The home screen, and the bars over the others.

use super::*;
use crate::disk::Root;
use crate::{Category, Files, Kind, items, size};
use rd_sdk::{Glyph, Rect, Screen, across, sized, sizedf};

pub(super) fn home(files: &Files, screen: &mut Screen<'_>) {
    let theme = screen.theme;
    let fonts = screen.fonts;
    let canvas = &mut *screen.canvas;
    let regular = &fonts.regular;
    canvas.text(
        &fonts.semibold,
        "Files",
        across(40),
        sized(80),
        sizedf(80.0),
        theme.text,
    );

    shaded(canvas, hero_area(), 0x5B_4BD6, 0xD9_467A);
    canvas.round(
        Rect::new(across(500), sized(220), sized(150), sized(150)),
        sizedf(75.0),
        WHITE,
        26,
    );
    canvas.round(
        Rect::new(across(440), sized(290), sized(90), sized(90)),
        sizedf(45.0),
        WHITE,
        20,
    );
    canvas.text(
        regular,
        "Stored by you",
        across(76),
        sized(228),
        sizedf(28.0),
        0xF1_E4FA,
    );
    let summary = &files.summary;
    let total: u64 = summary.bytes.iter().sum();
    canvas.text(
        &fonts.semibold,
        &size(total),
        across(72),
        sized(268),
        sizedf(80.0),
        WHITE,
    );
    let count = match summary.files {
        1 => "1 file".into(),
        n => format!("{n} files"),
    };
    canvas.text(
        regular,
        &count,
        across(76),
        sized(372),
        sizedf(28.0),
        0xF1_E4FA,
    );
    // One bar, shared out between the kinds of file.
    let colours = [WHITE, 0xFF_D166, 0x7F_E7DC, 0xC4_B5FD];
    canvas.round(
        Rect::new(across(76), sized(418), sized(568), sized(14)),
        sizedf(7.0),
        WHITE,
        60,
    );
    let mut x = across(76);
    for (at, &bytes) in summary.bytes.iter().enumerate() {
        let width = (bytes * u64::from(sized(568)))
            .checked_div(total)
            .unwrap_or(0) as u32;
        if width > 0 {
            let part = Rect::new(x, sized(418), width.min(across(644) - x), sized(14));
            canvas.round(part, sizedf(7.0), colours[at], 255);
            x += width;
        }
    }
    for (at, name) in ["Pictures", "Text", "Zip", "Other"].iter().enumerate() {
        let x = across(76) + at as u32 * sized(146);
        canvas.round(
            Rect::new(x, sized(456), sized(16), sized(16)),
            sizedf(8.0),
            colours[at],
            255,
        );
        canvas.text(
            regular,
            name,
            x + sized(28),
            sized(450),
            sizedf(24.0),
            WHITE,
        );
    }

    let kinds = [Kind::Picture, Kind::Text, Kind::Archive, Kind::Other];
    for (at, (category, kind)) in Category::ALL.into_iter().zip(kinds).enumerate() {
        let area = chip(at);
        let colour = kind_colour(kind);
        canvas.round(area, sizedf(34.0), colour, 40);
        canvas.round(
            Rect::new(area.x + sized(62), area.y + sized(16), sized(26), sized(26)),
            sizedf(13.0),
            colour,
            255,
        );
        let below = Rect::new(area.x, area.y + sized(48), area.width, sized(44));
        label(
            canvas,
            &fonts.semibold,
            category.name(),
            below,
            sizedf(24.0),
            theme.text,
        );
    }

    canvas.text(
        &fonts.semibold,
        "Locations",
        across(44),
        sized(640),
        sizedf(30.0),
        theme.text,
    );
    for &(root, count) in &summary.places {
        let area = files.place_area(root);
        surface(canvas, area, theme);
        let colour = match root {
            Root::Shared => 0x6D_5BD0,
            Root::Card => 0x17_9C8B,
            Root::System => 0x4A_5568,
        };
        let tile = Rect::new(area.x + sized(24), area.y + sized(24), sized(82), sized(82));
        canvas.round(tile, sizedf(41.0), colour, 255);
        let middle = (tile.x + sized(41), tile.y + sized(41));
        match root {
            Root::Shared => canvas.glyph(Glyph::Files, middle, sized(48), WHITE, colour),
            Root::System => canvas.glyph(Glyph::Settings, middle, sized(48), WHITE, colour),
            Root::Card => {
                let body = Rect::new(tile.x + sized(25), tile.y + sized(19), sized(32), sized(44));
                canvas.round(body, sizedf(8.0), WHITE, 255);
                for x in [sized(6), sized(13), sized(20)] {
                    let contact = Rect::new(body.x + x, body.y + sized(6), sized(5), sized(12));
                    canvas.round(contact, sizedf(2.5), colour, 255);
                }
            }
        }
        let (x, y) = if root == Root::System {
            (area.x + sized(130), area.y + sized(28))
        } else {
            (area.x + sized(28), area.y + sized(122))
        };
        canvas.text(&fonts.semibold, root.name(), x, y, sizedf(32.0), theme.text);
        let holds = if root == Root::System {
            "Read only".into()
        } else {
            items(count)
        };
        canvas.text(regular, &holds, x, y + sized(44), sizedf(24.0), theme.muted);
    }
    for (area, name, about) in [
        (
            favourites_area(),
            "Favourites",
            items(files.favourites.len()),
        ),
        (bin_area(), "Recycle bin", "Deleted files".into()),
    ] {
        surface(canvas, area, theme);
        canvas.text(
            &fonts.semibold,
            name,
            area.x + sized(28),
            area.y + sized(28),
            sizedf(32.0),
            theme.text,
        );
        canvas.text(
            regular,
            &about,
            area.x + sized(28),
            area.y + sized(76),
            sizedf(24.0),
            theme.muted,
        );
    }
}

pub(super) fn round_button(screen: &mut Screen<'_>, area: Rect, on: bool) {
    let theme = screen.theme;
    if on {
        screen.canvas.round(area, sizedf(48.0), theme.accent, 255);
    } else {
        screen
            .canvas
            .round(area, sizedf(48.0), theme.card, theme.card_alpha);
    }
}

/// What this is. There is no button to go back: swiping in from a side does that.
pub(super) fn heading(screen: &mut Screen<'_>, title: &str, width: u32) {
    let theme = screen.theme;
    let fonts = screen.fonts;
    let title = fit(&fonts.semibold, title, width, sizedf(56.0));
    screen.canvas.text(
        &fonts.semibold,
        &title,
        across(40),
        sized(70),
        sizedf(56.0),
        theme.text,
    );
}

/// The path, each part of which can be tapped.
pub(super) fn path_bar(files: &Files, screen: &mut Screen<'_>) {
    let theme = screen.theme;
    let fonts = screen.fonts;
    let crumbs = files.crumbs();
    let last = crumbs.len().saturating_sub(1);
    for (at, (_, name, area)) in crumbs.iter().enumerate() {
        let here = at == last;
        let (fill, alpha, ink) = if here {
            (theme.accent, 36, theme.accent)
        } else {
            (theme.card, theme.card_alpha, theme.muted)
        };
        screen.canvas.round(*area, sizedf(28.0), fill, alpha);
        label(
            screen.canvas,
            &fonts.semibold,
            name,
            *area,
            sizedf(24.0),
            ink,
        );
        if !here {
            let x = area.x + area.width + sized(6);
            screen.canvas.text(
                &fonts.regular,
                "\u{203a}",
                x,
                area.y + sized(4),
                sizedf(36.0),
                theme.muted,
            );
        }
    }
}

/// The top of a list: its buttons, its name, and the path or the search.
pub(super) fn toolbar(files: &Files, screen: &mut Screen<'_>) {
    let theme = screen.theme;
    let fonts = screen.fonts;
    heading(screen, &files.title(), sized(420));
    let ink = theme.text;
    if files.selecting {
        round_button(screen, more_area(), false);
        label(
            screen.canvas,
            &fonts.semibold,
            "All",
            more_area(),
            sizedf(28.0),
            ink,
        );
    } else {
        let searching = files.query.is_some();
        round_button(screen, search_area(), searching);
        let lens = if searching { theme.on_accent } else { ink };
        screen.canvas.ring(
            (search_area().x + sized(43), search_area().y + sized(43)),
            sizedf(17.0),
            sizedf(3.0),
            lens,
            255,
        );
        for step in 0..sized(14) {
            let dot = Rect::new(
                search_area().x + sized(54) + step,
                search_area().y + sized(54) + step,
                sized(6),
                sized(6),
            );
            screen.canvas.round(dot, sizedf(3.0), lens, 255);
        }
        round_button(screen, more_area(), false);
        for at in 0..3 {
            let dot = Rect::new(
                more_area().x + sized(44),
                more_area().y + sized(26) + at * sized(18),
                sized(9),
                sized(9),
            );
            screen.canvas.round(dot, sizedf(4.5), ink, 255);
        }
    }
    if let Some(query) = &files.query {
        let area = Rect::new(across(36), sized(164), sized(648), sized(68));
        screen.field(area, query, "Search here and below", files.typing);
        return;
    }
    path_bar(files, screen);
}

pub(super) fn footer(files: &Files, screen: &mut Screen<'_>) {
    let theme = screen.theme;
    let fonts = screen.fonts;
    let actions = files.actions();
    if actions.is_empty() {
        return;
    }
    screen
        .canvas
        .shadow(bar_area(), sizedf(56.0), sized(36), 70);
    screen
        .canvas
        .round(bar_area(), sizedf(56.0), theme.bottom, 255);
    screen
        .canvas
        .round(bar_area(), sizedf(56.0), theme.card, theme.card_alpha);
    for (at, name) in actions.iter().enumerate() {
        let ink = match *name {
            "Delete" => DANGER,
            "Paste here" | "Restore" => theme.accent,
            _ => theme.text,
        };
        let area = action(actions.len(), at);
        label(
            screen.canvas,
            &fonts.semibold,
            name,
            area,
            sizedf(28.0),
            ink,
        );
    }
}
