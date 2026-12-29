//! A file that has been opened.

use super::*;
use crate::open::{Editor, Opened, Viewer};
use crate::{Files, items};
use rd_sdk::{Canvas, HEIGHT, Rect, Screen, WIDTH, keyboard_top};

pub(super) fn viewer(files: &Files, screen: &mut Screen<'_>, viewer: &Viewer) {
    let fonts = screen.fonts;
    let path = viewer.path();
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    screen.canvas.fill(Rect::new(0, 0, WIDTH, HEIGHT), 0);
    let title = fit(&fonts.semibold, &name, 640, 32.0);
    screen
        .canvas
        .text(&fonts.semibold, &title, 40, 68, 32.0, WHITE);
    let place = format!("{} of {}", viewer.at + 1, viewer.count());
    screen
        .canvas
        .text(&fonts.regular, &place, 40, 116, 26.0, 0xA0_A0A8);
    let area = Rect::new(0, 180, WIDTH, 1032);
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
            32.0,
            WHITE,
        ),
    }
    button(screen, ZOOM_OUT, "\u{2212}", WHITE, 40, WHITE);
    button(screen, ZOOM_IN, "+", WHITE, 40, WHITE);
    if files.writable(&path) {
        button(screen, VIEW_DELETE, "Delete", DANGER, 255, WHITE);
    }
}

pub(super) fn editor(files: &Files, screen: &mut Screen<'_>, editor: &Editor) {
    let theme = screen.theme;
    let fonts = screen.fonts;
    let font = &fonts.regular;
    let bottom = if files.typing { keyboard_top() } else { HEIGHT };
    let measure = |c: char| font.width(c.encode_utf8(&mut [0; 4]), 30.0);
    let (left, right) = (48, WIDTH - 52);
    let line = LINE as i32;
    let room = ((bottom - PAGE) / LINE) as usize;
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

    let mut page = Canvas::new(WIDTH, HEIGHT);
    page.gradient(theme.top, theme.bottom);
    // The line with the cursor on it is the last shown that begins at or before it.
    let on = lines
        .iter()
        .rposition(|l| l.start <= editor.cursor && editor.cursor <= l.end);
    for (at, shown) in lines.iter().enumerate() {
        let Some(y) = (PAGE + at as u32 * LINE).checked_sub(window.down as u32) else {
            continue;
        };
        page.text(font, &shown.text, left, y, 30.0, theme.text);
        if on == Some(at) && files.typing {
            let x = shown
                .ends
                .iter()
                .take_while(|(before, _)| *before < editor.cursor)
                .last()
                .map_or(left, |&(_, x)| x);
            page.fill(Rect::new(x, y, 3, 38), theme.accent);
        }
    }
    screen.canvas.blit(&page, 0, 0, PAGE, bottom);
    // How far through the text this is.
    let end = lines
        .iter()
        .take(room)
        .next_back()
        .map_or(0, |line| line.end);
    if window.top > 0 || end < doc.len() {
        let track = track(bottom);
        let height = u64::from(track.height - 80);
        let y = PAGE + (window.top * height / doc.len().max(1)) as u32;
        let thumb = Rect::new(WIDTH - 20, y, 10, 80);
        screen.canvas.round(thumb, 5.0, theme.muted, 160);
    }
    window.lines = lines;
    drop(window);

    let name = editor.path.file_name().unwrap_or_default();
    let name = fit(&fonts.semibold, &name.to_string_lossy(), 270, 36.0);
    screen
        .canvas
        .text(&fonts.semibold, &name, 40, 82, 36.0, theme.text);
    if files.typing {
        button(
            screen,
            DONE,
            "Done",
            theme.card,
            theme.card_alpha,
            theme.text,
        );
    }
    if !editor.writable {
        let x = 516;
        screen
            .canvas
            .text(&fonts.regular, "Read only", x, 90, 28.0, theme.muted);
    } else if editor.unsaved {
        button(screen, SAVE, "Save", theme.accent, 255, theme.on_accent);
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
            heading(screen, &name, 640);
            let count = items(names.len());
            screen
                .canvas
                .text(&fonts.regular, &count, 42, 150, 26.0, theme.muted);
            for (at, inside) in names.iter().take(20).enumerate() {
                let inside = fit(&fonts.regular, inside, 600, 28.0);
                let y = 220 + at as u32 * LINE;
                screen
                    .canvas
                    .text(&fonts.regular, &inside, 48, y, 28.0, theme.text);
            }
            if files.writable(path) {
                button(
                    screen,
                    EXTRACT,
                    "Extract here",
                    theme.accent,
                    255,
                    theme.on_accent,
                );
            }
        }
        Opened::Other(item) => {
            heading(screen, &item.name, 640);
            screen.centred("No preview for this file", 620, 32.0);
            button(screen, EXTRACT, "Details", theme.accent, 36, theme.accent);
        }
    }
}
