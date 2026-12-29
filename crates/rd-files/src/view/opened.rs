//! A file that has been opened.

use super::*;
use crate::open::{Editor, Opened, Viewer};
use crate::{Files, items};
use rd_sdk::{Canvas, Rect, Screen, across, keyboard_top, sized, sizedf};

pub(super) fn viewer(files: &Files, screen: &mut Screen<'_>, viewer: &Viewer) {
    let fonts = screen.fonts;
    let path = viewer.path();
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    screen.canvas.fill(
        Rect::new(0, 0, rd_sdk::area().width, rd_sdk::area().height),
        0,
    );
    let title = fit(&fonts.semibold, &name, sized(640), sizedf(32.0));
    screen.canvas.text(
        &fonts.semibold,
        &title,
        across(40),
        sized(68),
        sizedf(32.0),
        WHITE,
    );
    let place = format!("{} of {}", viewer.at + 1, viewer.count());
    screen.canvas.text(
        &fonts.regular,
        &place,
        across(40),
        sized(116),
        sizedf(26.0),
        0xA0_A0A8,
    );
    let area = Rect::new(0, sized(180), rd_sdk::area().width, sized(1032));
    match &viewer.picture {
        Some(picture) => {
            picture
                .0
                .draw_zoomed(screen.canvas, area, viewer.zoom, viewer.moved);
        }
        None => label(
            screen.canvas,
            &fonts.semibold,
            "Cannot show this picture",
            area,
            sizedf(32.0),
            WHITE,
        ),
    }
    button(screen, zoom_out_area(), "\u{2212}", WHITE, 40, WHITE);
    button(screen, zoom_in_area(), "+", WHITE, 40, WHITE);
    if files.writable(&path) {
        button(screen, view_delete_area(), "Delete", DANGER, 255, WHITE);
    }
}

pub(super) fn editor(files: &Files, screen: &mut Screen<'_>, editor: &Editor) {
    let theme = screen.theme;
    let fonts = screen.fonts;
    let font = &fonts.regular;
    let bottom = if files.typing {
        keyboard_top()
    } else {
        rd_sdk::area().height
    };
    let measure = |c: char| font.width(c.encode_utf8(&mut [0; 4]), sizedf(30.0));
    let (left, right) = (across(48), rd_sdk::area().width - across(52));
    let line = line_height() as i32;
    let room = ((bottom - page_top()) / line_height()) as usize;
    let doc = editor.doc.borrow();
    let mut window = editor.window.borrow_mut();

    // Turn the pixels scrolled into lines passed.
    while window.down >= line {
        let next = doc.lines(window.top, 2, left, right, &measure);
        let Some(next) = next.get(1) else {
            window.down = 0;
            break;
        };
        window.top = next.start;
        window.down -= line;
    }
    while window.down < 0 {
        let Some(before) = doc.line_before(window.top, left, right, &measure) else {
            window.down = 0;
            break;
        };
        window.top = before;
        window.down += line;
    }

    let mut lines = doc.lines(window.top, room + 2, left, right, &measure);
    // Bring the cursor into view when it has moved while typing.
    if files.typing && window.followed != Some(editor.cursor) {
        let seen = lines
            .iter()
            .take(room.saturating_sub(1))
            .any(|l| l.start <= editor.cursor && editor.cursor <= l.end);
        if !seen {
            let at = doc.lines(editor.cursor, 1, left, right, &measure);
            let mut top = at.first().map_or(0, |line| line.start);
            for _ in 0..room / 2 {
                top = doc.line_before(top, left, right, &measure).unwrap_or(top);
            }
            window.top = top;
            window.down = 0;
            lines = doc.lines(top, room + 2, left, right, &measure);
        }
        window.followed = Some(editor.cursor);
    }
    window.top = lines.first().map_or(0, |line| line.start);

    let mut page = Canvas::new(rd_sdk::area().width, rd_sdk::area().height);
    page.gradient(theme.top, theme.bottom);
    // The line with the cursor on it is the last shown that begins at or before it.
    let on = lines
        .iter()
        .rposition(|l| l.start <= editor.cursor && editor.cursor <= l.end);
    for (at, shown) in lines.iter().enumerate() {
        let Some(y) = (page_top() + at as u32 * line_height()).checked_sub(window.down as u32)
        else {
            continue;
        };
        page.text(font, &shown.text, left, y, sizedf(30.0), theme.text);
        if on == Some(at) && files.typing {
            let x = shown
                .ends
                .iter()
                .take_while(|(before, _)| *before < editor.cursor)
                .last()
                .map_or(left, |&(_, x)| x);
            page.fill(Rect::new(x, y, sized(3), sized(38)), theme.accent);
        }
    }
    screen.canvas.blit(&page, 0, 0, page_top(), bottom);
    // How far through the text this is.
    let end = lines
        .iter()
        .take(room)
        .next_back()
        .map_or(0, |line| line.end);
    if window.top > 0 || end < doc.len() {
        let track = track(bottom);
        let height = u64::from(track.height - sized(80));
        let y = page_top() + (window.top * height / doc.len().max(1)) as u32;
        let thumb = Rect::new(rd_sdk::area().width - sized(20), y, sized(10), sized(80));
        screen.canvas.round(thumb, sizedf(5.0), theme.muted, 160);
    }
    window.lines = lines;
    drop(window);

    let name = editor.path.file_name().unwrap_or_default();
    let name = fit(
        &fonts.semibold,
        &name.to_string_lossy(),
        sized(270),
        sizedf(36.0),
    );
    screen.canvas.text(
        &fonts.semibold,
        &name,
        across(40),
        sized(82),
        sizedf(36.0),
        theme.text,
    );
    if files.typing {
        button(
            screen,
            done_area(),
            "Done",
            theme.card,
            theme.card_alpha,
            theme.text,
        );
    }
    if !editor.writable {
        let x = across(516);
        screen.canvas.text(
            &fonts.regular,
            "Read only",
            x,
            sized(90),
            sizedf(28.0),
            theme.muted,
        );
    } else if editor.unsaved {
        button(
            screen,
            save_area(),
            "Save",
            theme.accent,
            255,
            theme.on_accent,
        );
    }
}

pub(super) fn opened(files: &Files, screen: &mut Screen<'_>, open: &Opened) {
    let theme = screen.theme;
    let fonts = screen.fonts;
    match open {
        Opened::Picture(view) => viewer(files, screen, view),
        Opened::Text(text) => editor(files, screen, text),
        Opened::Archive(path, names) => {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            heading(screen, &name, sized(640));
            let count = items(names.len());
            screen.canvas.text(
                &fonts.regular,
                &count,
                across(42),
                sized(150),
                sizedf(26.0),
                theme.muted,
            );
            for (at, inside) in names.iter().take(20).enumerate() {
                let inside = fit(&fonts.regular, inside, sized(600), sizedf(28.0));
                let y = sized(220) + at as u32 * line_height();
                screen.canvas.text(
                    &fonts.regular,
                    &inside,
                    across(48),
                    y,
                    sizedf(28.0),
                    theme.text,
                );
            }
            if files.writable(path) {
                button(
                    screen,
                    extract_area(),
                    "Extract here",
                    theme.accent,
                    255,
                    theme.on_accent,
                );
            }
        }
        Opened::Other(item) => {
            heading(screen, &item.name, sized(640));
            screen.centred("No preview for this file", sized(620), sizedf(32.0));
            button(
                screen,
                extract_area(),
                "Details",
                theme.accent,
                36,
                theme.accent,
            );
        }
    }
}
