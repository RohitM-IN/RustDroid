//! A folder or category: rows or tiles.

use super::*;
use crate::disk::Item;
use crate::{At, Files, Kind, Preview, date, size};
use rd_sdk::{Canvas, Fonts, Rect, Screen, Theme, across, sized, sizedf};

pub(super) fn about(files: &Files, item: &Item) -> String {
    // Away from its own folder, say where it is.
    let elsewhere = files.folder().as_deref() != item.path.parent() && files.at != At::Bin;
    let detail = if item.folder {
        "Folder".into()
    } else if files.sort == crate::Sort::Date {
        format!("{} \u{b7} {}", size(item.size), date(item.changed))
    } else {
        size(item.size)
    };
    match item.path.parent().filter(|_| elsewhere) {
        Some(parent) => format!("{detail} \u{b7} {}", files.roots.describe(parent)),
        None => detail,
    }
}

pub(super) fn mark(files: &Files, canvas: &mut Canvas, area: Rect, item: &Item, theme: Theme) {
    if !files.selecting {
        return;
    }
    let chosen = files.selected.contains(&item.path);
    if chosen {
        canvas.round(area, sizedf(40.0), theme.accent, 48);
    }
    let y = if files.rows {
        area.y + sized(32)
    } else {
        area.y + sized(24)
    };
    let tick = Rect::new(area.x + area.width - sized(68), y, sized(44), sized(44));
    canvas.round(
        tick,
        sizedf(22.0),
        if chosen { theme.accent } else { WHITE },
        255,
    );
    let inside = Rect::new(tick.x + sized(14), tick.y + sized(14), sized(16), sized(16));
    let dot = if chosen { theme.on_accent } else { 0xD0_D0D8 };
    canvas.round(inside, sizedf(8.0), dot, 255);
}

pub(super) fn row(
    files: &Files,
    list: &mut Canvas,
    fonts: &Fonts,
    theme: Theme,
    item: &Item,
    area: Rect,
) {
    let kind = Kind::of(item);
    let tile = Rect::new(area.x + sized(8), area.y + sized(18), sized(76), sized(76));
    list.round(tile, sizedf(26.0), kind_colour(kind), 255);
    if item.folder {
        folder_mark(list, tile, WHITE);
    } else {
        let extension = fit(
            &fonts.semibold,
            &item.extension().to_uppercase(),
            sized(68),
            sizedf(22.0),
        );
        label(list, &fonts.semibold, &extension, tile, sizedf(22.0), WHITE);
    }
    let x = area.x + sized(108);
    let name = fit(&fonts.semibold, &item.name, sized(460), sizedf(30.0));
    list.text(
        &fonts.semibold,
        &name,
        x,
        area.y + sized(22),
        sizedf(30.0),
        theme.text,
    );
    let detail = fit(
        &fonts.regular,
        &about(files, item),
        sized(460),
        sizedf(24.0),
    );
    list.text(
        &fonts.regular,
        &detail,
        x,
        area.y + sized(66),
        sizedf(24.0),
        theme.muted,
    );
}

pub(super) fn tile(
    files: &Files,
    list: &mut Canvas,
    fonts: &Fonts,
    theme: Theme,
    item: &Item,
    area: Rect,
) {
    let kind = Kind::of(item);
    let colour = kind_colour(kind);
    surface(list, area, theme);
    let window = Rect::new(
        area.x + sized(12),
        area.y + sized(12),
        area.width - sized(24),
        sized(180),
    );
    list.round(window, sizedf(30.0), colour, 34);
    let preview = files.previews.get(&item.path).map(|(_, preview)| preview);
    match preview {
        Some(Preview::Picture(picture)) => {
            let inner = Rect::new(
                window.x + sized(16),
                window.y + sized(16),
                sized(256),
                sized(148),
            );
            picture.0.draw(list, inner);
        }
        Some(Preview::Lines(lines)) if !lines.is_empty() => {
            for (at, line) in lines.iter().enumerate() {
                let line = fit(&fonts.regular, line, window.width - sized(40), sizedf(22.0));
                let y = window.y + sized(24) + at as u32 * sized(36);
                list.text(
                    &fonts.regular,
                    &line,
                    window.x + sized(20),
                    y,
                    sizedf(22.0),
                    theme.text,
                );
            }
        }
        _ if item.folder => {
            let mark = Rect::new(window.x + sized(54), window.y, sized(180), sized(180));
            folder_mark(list, mark, colour);
        }
        _ => {
            let extension = item.extension().to_uppercase();
            label(
                list,
                &fonts.semibold,
                &extension,
                window,
                sizedf(44.0),
                colour,
            );
        }
    }
    let x = area.x + sized(28);
    let name = fit(
        &fonts.semibold,
        &item.name,
        area.width - sized(56),
        sizedf(30.0),
    );
    list.text(
        &fonts.semibold,
        &name,
        x,
        area.y + sized(210),
        sizedf(30.0),
        theme.text,
    );
    let detail = fit(
        &fonts.regular,
        &about(files, item),
        area.width - sized(56),
        sizedf(24.0),
    );
    list.text(
        &fonts.regular,
        &detail,
        x,
        area.y + sized(254),
        sizedf(24.0),
        theme.muted,
    );
}

/// The entries, drawn apart so that they scroll away under the heading.
pub(super) fn entries(files: &Files, screen: &mut Screen<'_>) {
    let theme = screen.theme;
    if files.items.is_empty() {
        let round = Rect::new(across(260), sized(520), sized(200), sized(200));
        screen.canvas.round(round, sizedf(100.0), theme.muted, 30);
        folder_mark(
            screen.canvas,
            Rect::new(across(285), sized(545), sized(150), sized(150)),
            theme.muted,
        );
        let empty = match (&files.query, &files.at) {
            (Some(_), _) => "No matches",
            (None, At::Favourites) => "Add a folder from its menu",
            _ => "Nothing here yet",
        };
        screen.centred(empty, sized(770), sizedf(34.0));
        return;
    }
    let mut list = Canvas::new(rd_sdk::area().width, rd_sdk::area().height);
    list.gradient(theme.top, theme.bottom);
    for (at, item) in files.items.iter().enumerate() {
        let Some(area) = files.cell(at) else { continue };
        if files.rows {
            row(files, &mut list, screen.fonts, theme, item, area);
        } else {
            tile(files, &mut list, screen.fonts, theme, item, area);
        }
        mark(files, &mut list, area, item, theme);
    }
    screen.canvas.blit(
        &list,
        0,
        0,
        list_top() - sized(16),
        rd_sdk::area().height - sized(60),
    );
}
