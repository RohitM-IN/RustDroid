//! A folder or category: rows or tiles.

use super::*;
use crate::disk::Item;
use crate::{At, Files, Kind, Preview, date, size};
use rd_sdk::{Canvas, Fonts, HEIGHT, Rect, Screen, Theme, WIDTH};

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
        canvas.round(area, 40.0, theme.accent, 48);
    }
    let y = if files.rows { area.y + 32 } else { area.y + 24 };
    let tick = Rect::new(area.x + area.width - 68, y, 44, 44);
    canvas.round(tick, 22.0, if chosen { theme.accent } else { WHITE }, 255);
    let inside = Rect::new(tick.x + 14, tick.y + 14, 16, 16);
    let dot = if chosen { theme.on_accent } else { 0xD0_D0D8 };
    canvas.round(inside, 8.0, dot, 255);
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
    let tile = Rect::new(area.x + 8, area.y + 18, 76, 76);
    list.round(tile, 26.0, kind_colour(kind), 255);
    if item.folder {
        folder_mark(list, tile, WHITE);
    } else {
        let extension = fit(&fonts.semibold, &item.extension().to_uppercase(), 68, 22.0);
        label(list, &fonts.semibold, &extension, tile, 22.0, WHITE);
    }
    let x = area.x + 108;
    let name = fit(&fonts.semibold, &item.name, 460, 30.0);
    list.text(&fonts.semibold, &name, x, area.y + 22, 30.0, theme.text);
    let detail = fit(&fonts.regular, &about(files, item), 460, 24.0);
    list.text(&fonts.regular, &detail, x, area.y + 66, 24.0, theme.muted);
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
    let window = Rect::new(area.x + 12, area.y + 12, area.width - 24, 180);
    list.round(window, 30.0, colour, 34);
    let preview = files.previews.get(&item.path).map(|(_, preview)| preview);
    match preview {
        Some(Preview::Picture(picture)) => {
            let inner = Rect::new(window.x + 16, window.y + 16, 256, 148);
            picture.0.draw(list, inner);
        }
        Some(Preview::Lines(lines)) if !lines.is_empty() => {
            for (at, line) in lines.iter().enumerate() {
                let line = fit(&fonts.regular, line, window.width - 40, 22.0);
                let y = window.y + 24 + at as u32 * 36;
                list.text(&fonts.regular, &line, window.x + 20, y, 22.0, theme.text);
            }
        }
        _ if item.folder => {
            let mark = Rect::new(window.x + 54, window.y, 180, 180);
            folder_mark(list, mark, colour);
        }
        _ => {
            let extension = item.extension().to_uppercase();
            label(list, &fonts.semibold, &extension, window, 44.0, colour);
        }
    }
    let x = area.x + 28;
    let name = fit(&fonts.semibold, &item.name, area.width - 56, 30.0);
    list.text(&fonts.semibold, &name, x, area.y + 210, 30.0, theme.text);
    let detail = fit(&fonts.regular, &about(files, item), area.width - 56, 24.0);
    list.text(&fonts.regular, &detail, x, area.y + 254, 24.0, theme.muted);
}

/// The entries, drawn apart so that they scroll away under the heading.
pub(super) fn entries(files: &Files, screen: &mut Screen<'_>) {
    let theme = screen.theme;
    if files.items.is_empty() {
        let round = Rect::new(260, 520, 200, 200);
        screen.canvas.round(round, 100.0, theme.muted, 30);
        folder_mark(screen.canvas, Rect::new(285, 545, 150, 150), theme.muted);
        let empty = match (&files.query, &files.at) {
            (Some(_), _) => "No matches",
            (None, At::Favourites) => "Add a folder from its menu",
            _ => "Nothing here yet",
        };
        screen.centred(empty, 770, 34.0);
        return;
    }
    let mut list = Canvas::new(WIDTH, HEIGHT);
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
    screen.canvas.blit(&list, 0, 0, TOP - 16, HEIGHT - 60);
}
