//! What is using the room.

use super::*;
use crate::{Files, Kind, size};
use rd_sdk::{Rect, Screen, across, sized, sizedf};

pub(super) fn storage(files: &Files, screen: &mut Screen<'_>) {
    let theme = screen.theme;
    let fonts = screen.fonts;
    heading(screen, "Storage", sized(640));
    path_bar(files, screen);
    let total: u64 = files.summary.bytes.iter().sum();
    let used = format!("{} in {} files of yours", size(total), files.summary.files);
    screen.canvas.text(
        &fonts.regular,
        &used,
        across(42),
        sized(250),
        sizedf(28.0),
        theme.muted,
    );
    if files.usage.free.is_empty() {
        button(
            screen,
            free_area(),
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
        surface(screen.canvas, free_area(), theme);
        let free = free.join("   ");
        label(
            screen.canvas,
            &fonts.semibold,
            &free,
            free_area(),
            sizedf(28.0),
            theme.text,
        );
    }
    screen.canvas.text(
        &fonts.semibold,
        "Taking the most",
        across(44),
        sized(444),
        sizedf(30.0),
        theme.text,
    );
    let most = files.usage.biggest.first().map_or(1, |(_, b)| (*b).max(1));
    for (at, (item, bytes)) in files.usage.biggest.iter().enumerate() {
        let area = big(at);
        let name = fit(&fonts.semibold, &item.name, sized(440), sizedf(28.0));
        let canvas = &mut *screen.canvas;
        canvas.text(
            &fonts.semibold,
            &name,
            across(48),
            area.y + sized(16),
            sizedf(28.0),
            theme.text,
        );
        let held = size(*bytes);
        let x = across(672) - fonts.regular.width(&held, 26.0);
        canvas.text(
            &fonts.regular,
            &held,
            x,
            area.y + sized(18),
            sizedf(26.0),
            theme.muted,
        );
        let width = (bytes * u64::from(sized(624)) / most).max(u64::from(sized(14))) as u32;
        canvas.round(
            Rect::new(across(48), area.y + sized(68), sized(624), sized(14)),
            sizedf(7.0),
            theme.muted,
            40,
        );
        let colour = kind_colour(Kind::of(item));
        canvas.round(
            Rect::new(across(48), area.y + sized(68), width, sized(14)),
            sizedf(7.0),
            colour,
            255,
        );
    }
}
