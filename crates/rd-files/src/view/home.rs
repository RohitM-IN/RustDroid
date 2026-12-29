//! The home screen, and the bars over the others.

use super::*;
use crate::disk::Root;
use crate::{Category, Files, Kind, items, size};
use rd_sdk::{Glyph, Rect, Screen};

pub(super) fn home(files: &Files, screen: &mut Screen<'_>) {
    let theme = screen.theme;
    let fonts = screen.fonts;
    let canvas = &mut *screen.canvas;
    let regular = &fonts.regular;
    canvas.text(&fonts.semibold, "Files", 40, 80, 80.0, theme.text);

    shaded(canvas, HERO, 0x5B_4BD6, 0xD9_467A);
    canvas.round(Rect::new(500, 220, 150, 150), 75.0, WHITE, 26);
    canvas.round(Rect::new(440, 290, 90, 90), 45.0, WHITE, 20);
    canvas.text(regular, "Stored by you", 76, 228, 28.0, 0xF1_E4FA);
    let summary = &files.summary;
    let total: u64 = summary.bytes.iter().sum();
    canvas.text(&fonts.semibold, &size(total), 72, 268, 80.0, WHITE);
    let count = match summary.files {
        1 => "1 file".into(),
        n => format!("{n} files"),
    };
    canvas.text(regular, &count, 76, 372, 28.0, 0xF1_E4FA);
    // One bar, shared out between the kinds of file.
    let colours = [WHITE, 0xFF_D166, 0x7F_E7DC, 0xC4_B5FD];
    canvas.round(Rect::new(76, 418, 568, 14), 7.0, WHITE, 60);
    let mut x = 76;
    for (at, &bytes) in summary.bytes.iter().enumerate() {
        let width = (bytes * 568).checked_div(total).unwrap_or(0) as u32;
        if width > 0 {
            let part = Rect::new(x, 418, width.min(644 - x), 14);
            canvas.round(part, 7.0, colours[at], 255);
            x += width;
        }
    }
    for (at, name) in ["Pictures", "Text", "Zip", "Other"].iter().enumerate() {
        let x = 76 + at as u32 * 146;
        canvas.round(Rect::new(x, 456, 16, 16), 8.0, colours[at], 255);
        canvas.text(regular, name, x + 28, 450, 24.0, WHITE);
    }

    let kinds = [Kind::Picture, Kind::Text, Kind::Archive, Kind::Other];
    for (at, (category, kind)) in Category::ALL.into_iter().zip(kinds).enumerate() {
        let area = chip(at);
        let colour = kind_colour(kind);
        canvas.round(area, 34.0, colour, 40);
        canvas.round(
            Rect::new(area.x + 62, area.y + 16, 26, 26),
            13.0,
            colour,
            255,
        );
        let below = Rect::new(area.x, area.y + 48, area.width, 44);
        label(
            canvas,
            &fonts.semibold,
            category.name(),
            below,
            24.0,
            theme.text,
        );
    }

    canvas.text(&fonts.semibold, "Locations", 44, 640, 30.0, theme.text);
    for &(root, count) in &summary.places {
        let area = files.place_area(root);
        surface(canvas, area, theme);
        let colour = match root {
            Root::Shared => 0x6D_5BD0,
            Root::Card => 0x17_9C8B,
            Root::System => 0x4A_5568,
        };
        let tile = Rect::new(area.x + 24, area.y + 24, 82, 82);
        canvas.round(tile, 41.0, colour, 255);
        let middle = (tile.x + 41, tile.y + 41);
        match root {
            Root::Shared => canvas.glyph(Glyph::Files, middle, 48, WHITE, colour),
            Root::System => canvas.glyph(Glyph::Settings, middle, 48, WHITE, colour),
            Root::Card => {
                let body = Rect::new(tile.x + 25, tile.y + 19, 32, 44);
                canvas.round(body, 8.0, WHITE, 255);
                for x in [6, 13, 20] {
                    let contact = Rect::new(body.x + x, body.y + 6, 5, 12);
                    canvas.round(contact, 2.5, colour, 255);
                }
            }
        }
        let (x, y) = if root == Root::System {
            (area.x + 130, area.y + 28)
        } else {
            (area.x + 28, area.y + 122)
        };
        canvas.text(&fonts.semibold, root.name(), x, y, 32.0, theme.text);
        let holds = if root == Root::System {
            "Read only".into()
        } else {
            items(count)
        };
        canvas.text(regular, &holds, x, y + 44, 24.0, theme.muted);
    }
    for (area, name, about) in [
        (FAVOURITES_TILE, "Favourites", items(files.favourites.len())),
        (BIN_TILE, "Recycle bin", "Deleted files".into()),
    ] {
        surface(canvas, area, theme);
        canvas.text(
            &fonts.semibold,
            name,
            area.x + 28,
            area.y + 28,
            32.0,
            theme.text,
        );
        canvas.text(regular, &about, area.x + 28, area.y + 76, 24.0, theme.muted);
    }
}

pub(super) fn round_button(screen: &mut Screen<'_>, area: Rect, on: bool) {
    let theme = screen.theme;
    if on {
        screen.canvas.round(area, 48.0, theme.accent, 255);
    } else {
        screen
            .canvas
            .round(area, 48.0, theme.card, theme.card_alpha);
    }
}

/// What this is. There is no button to go back: swiping in from a side does that.
pub(super) fn heading(screen: &mut Screen<'_>, title: &str, width: u32) {
    let theme = screen.theme;
    let fonts = screen.fonts;
    let title = fit(&fonts.semibold, title, width, 56.0);
    screen
        .canvas
        .text(&fonts.semibold, &title, 40, 70, 56.0, theme.text);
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
        screen.canvas.round(*area, 28.0, fill, alpha);
        label(screen.canvas, &fonts.semibold, name, *area, 24.0, ink);
        if !here {
            let x = area.x + area.width + 6;
            screen
                .canvas
                .text(&fonts.regular, "\u{203a}", x, area.y + 4, 36.0, theme.muted);
        }
    }
}

/// The top of a list: its buttons, its name, and the path or the search.
pub(super) fn toolbar(files: &Files, screen: &mut Screen<'_>) {
    let theme = screen.theme;
    let fonts = screen.fonts;
    heading(screen, &files.title(), 420);
    let ink = theme.text;
    if files.selecting {
        round_button(screen, MORE, false);
        label(screen.canvas, &fonts.semibold, "All", MORE, 28.0, ink);
    } else {
        let searching = files.query.is_some();
        round_button(screen, SEARCH, searching);
        let lens = if searching { theme.on_accent } else { ink };
        screen
            .canvas
            .ring((SEARCH.x + 43, SEARCH.y + 43), 17.0, 3.0, lens, 255);
        for step in 0..14 {
            let dot = Rect::new(SEARCH.x + 54 + step, SEARCH.y + 54 + step, 6, 6);
            screen.canvas.round(dot, 3.0, lens, 255);
        }
        round_button(screen, MORE, false);
        for at in 0..3 {
            let dot = Rect::new(MORE.x + 44, MORE.y + 26 + at * 18, 9, 9);
            screen.canvas.round(dot, 4.5, ink, 255);
        }
    }
    if let Some(query) = &files.query {
        let area = Rect::new(36, 164, 648, 68);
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
    screen.canvas.shadow(BAR, 56.0, 36, 70);
    screen.canvas.round(BAR, 56.0, theme.bottom, 255);
    screen.canvas.round(BAR, 56.0, theme.card, theme.card_alpha);
    for (at, name) in actions.iter().enumerate() {
        let ink = match *name {
            "Delete" => DANGER,
            "Paste here" | "Restore" => theme.accent,
            _ => theme.text,
        };
        let area = action(actions.len(), at);
        label(screen.canvas, &fonts.semibold, name, area, 28.0, ink);
    }
}
