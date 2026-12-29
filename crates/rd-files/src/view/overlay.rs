//! What comes up over a screen: menus, questions, progress and notices.

use super::*;
use crate::{Dialog, Files, Sure, items};
use rd_sdk::{HEIGHT, Rect, Screen, WIDTH};

pub(super) fn menu(screen: &mut Screen<'_>, options: &[&str]) {
    let theme = screen.theme;
    let fonts = screen.fonts;
    raised(screen.canvas, menu_sheet(options.len()), theme);
    for (at, name) in options.iter().enumerate() {
        let area = option(options.len(), at);
        let ink = if name.starts_with("Empty") {
            DANGER
        } else {
            theme.text
        };
        screen
            .canvas
            .text(&fonts.semibold, name, area.x + 40, area.y + 30, 30.0, ink);
    }
}

pub(super) fn question(files: &Files, screen: &mut Screen<'_>, dialog: &Dialog) {
    let theme = screen.theme;
    let fonts = screen.fonts;
    if let Dialog::Menu(options) = dialog {
        menu(screen, options);
        return;
    }
    if let Dialog::Details(rows) = dialog {
        let height = rows.len() as u32 * 68 + 130;
        let area = Rect::new(36, HEIGHT - 24 - height, 648, height);
        raised(screen.canvas, area, theme);
        screen.canvas.text(
            &fonts.semibold,
            "Details",
            72,
            area.y + 34,
            38.0,
            theme.text,
        );
        for (at, (what, value)) in rows.iter().enumerate() {
            let y = area.y + 110 + at as u32 * 68;
            screen
                .canvas
                .text(&fonts.regular, what, 72, y, 28.0, theme.muted);
            let value = fit(&fonts.regular, value, 420, 28.0);
            screen
                .canvas
                .text(&fonts.regular, &value, 232, y, 28.0, theme.text);
        }
        return;
    }
    let area = sheet(dialog);
    let (title, warning, [no, yes]) = match dialog {
        Dialog::Name(naming, _) => {
            let (title, yes) = match naming {
                crate::Naming::Folder => ("New folder", "Create"),
                crate::Naming::File => ("New text file", "Create"),
                crate::Naming::Rename(_) => ("Rename", "Rename"),
                crate::Naming::Archive(_) => ("Compress to zip", "Compress"),
            };
            (title.to_owned(), "", ["Cancel", yes])
        }
        Dialog::Confirm(Sure::Delete(paths)) => (
            format!("Delete {} for good?", items(paths.len())),
            "This cannot be undone.",
            ["Cancel", "Delete"],
        ),
        Dialog::Confirm(Sure::EmptyBin) => (
            "Empty the recycle bin?".to_owned(),
            "This cannot be undone.",
            ["Cancel", "Empty"],
        ),
        _ => ("Save changes?".to_owned(), "", ["Discard", "Save"]),
    };
    raised(screen.canvas, area, theme);
    let x = area.x + 36;
    screen
        .canvas
        .text(&fonts.semibold, &title, x, area.y + 34, 38.0, theme.text);
    if let Dialog::Name(_, name) = dialog {
        let field = Rect::new(area.x + 28, area.y + 100, area.width - 56, 80);
        screen.field(field, name, "Name", files.typing);
    }
    screen
        .canvas
        .text(&fonts.regular, warning, x, area.y + 116, 28.0, theme.muted);
    let destructive = matches!(dialog, Dialog::Confirm(_));
    let (fill, ink) = if destructive {
        (DANGER, WHITE)
    } else {
        (theme.accent, theme.on_accent)
    };
    let [cancel, done] = buttons(area);
    button(screen, cancel, no, theme.muted, 45, theme.text);
    button(screen, done, yes, fill, 255, ink);
}

pub(super) fn progress(files: &Files, screen: &mut Screen<'_>) {
    let theme = screen.theme;
    let fonts = screen.fonts;
    raised(screen.canvas, PROGRESS, theme);
    let (done, total) = files.progress;
    let part = (done * 576).checked_div(total).unwrap_or(0).min(576) as u32;
    screen
        .canvas
        .text(&fonts.semibold, "Working", 72, 574, 38.0, theme.text);
    let percent = format!("{}%", part * 100 / 576);
    screen
        .canvas
        .text(&fonts.regular, &percent, 72, 636, 28.0, theme.muted);
    screen
        .canvas
        .round(Rect::new(72, 686, 576, 16), 8.0, theme.muted, 60);
    if part > 0 {
        let filled = Rect::new(72, 686, part.max(16), 16);
        screen.canvas.round(filled, 8.0, theme.accent, 255);
    }
    button(screen, CANCEL_JOB, "Cancel", theme.muted, 45, theme.text);
}

/// What the last action came to, over whatever is showing.
pub(super) fn toast(files: &Files, screen: &mut Screen<'_>) {
    let theme = screen.theme;
    let fonts = screen.fonts;
    if files.note.is_empty() || files.dialog.is_some() {
        return;
    }
    let note = fit(&fonts.regular, &files.note, 560, 26.0);
    let width = fonts.regular.width(&note, 26.0) + 64;
    let pill = Rect::new((WIDTH - width) / 2, BAR.y - 80, width, 62);
    screen.canvas.round(pill, 31.0, theme.text, 235);
    label(screen.canvas, &fonts.regular, &note, pill, 26.0, theme.top);
}
