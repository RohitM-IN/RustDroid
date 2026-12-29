//! What is using the room.

use super::*;
use crate::{Files, Kind, size};
use rd_sdk::{Rect, Screen};

pub(super) fn storage(files: &Files, screen: &mut Screen<'_>) {
    let theme = screen.theme;
    let fonts = screen.fonts;
    heading(screen, "Storage", 640);
    path_bar(files, screen);
    let total: u64 = files.summary.bytes.iter().sum();
    let used = format!("{} in {} files of yours", size(total), files.summary.files);
    screen
        .canvas
        .text(&fonts.regular, &used, 42, 250, 28.0, theme.muted);
    if files.usage.free.is_empty() {
        button(
            screen,
            FREE,
            "Show free space",
            theme.accent,
            36,
            theme.accent,
        );
    } else {
        let free: Vec<String> = files
            .usage
            .free
            .iter()
            .filter(|(at, _)| at == "/data" || at == "/sdcard")
            .map(|(at, bytes)| {
                let name = if at == "/sdcard" { "SD card" } else { "Device" };
                format!("{name}: {} free", size(*bytes))
            })
            .collect();
        surface(screen.canvas, FREE, theme);
        let free = free.join("   ");
        label(
            screen.canvas,
            &fonts.semibold,
            &free,
            FREE,
            28.0,
            theme.text,
        );
    }
    screen.canvas.text(
        &fonts.semibold,
        "Taking the most",
        44,
        444,
        30.0,
        theme.text,
    );
    let most = files.usage.biggest.first().map_or(1, |(_, b)| (*b).max(1));
    for (at, (item, bytes)) in files.usage.biggest.iter().enumerate() {
        let area = big(at);
        let name = fit(&fonts.semibold, &item.name, 440, 28.0);
        let canvas = &mut *screen.canvas;
        canvas.text(&fonts.semibold, &name, 48, area.y + 16, 28.0, theme.text);
        let held = size(*bytes);
        let x = 672 - fonts.regular.width(&held, 26.0);
        canvas.text(&fonts.regular, &held, x, area.y + 18, 26.0, theme.muted);
        let width = (bytes * 624 / most).max(14) as u32;
        canvas.round(Rect::new(48, area.y + 68, 624, 14), 7.0, theme.muted, 40);
        let colour = kind_colour(Kind::of(item));
        canvas.round(Rect::new(48, area.y + 68, width, 14), 7.0, colour, 255);
    }
}
