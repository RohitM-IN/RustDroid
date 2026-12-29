//! A file that has been opened.

use super::{Msg, line_height};
use crate::open::{Editor, Opened, Viewer};
use crate::{Files, items};
use rd_sdk::design::{self, Drawing, Height, Page, Paint, Tone};
use rd_sdk::{Rect, sized, sizedf};
use std::rc::Rc;

fn name(path: &std::path::Path) -> String {
    let name = path.file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

fn viewer(files: &Files, viewer: &Viewer) -> Page<Msg> {
    let path = viewer.path();
    let place = format!("{} of {}", viewer.at + 1, viewer.count());
    let page = Page::new(name(&path))
        .note(place)
        .viewer(
            viewer.picture.clone(),
            viewer.zoom,
            viewer.moved,
            Msg::Gesture,
        )
        .tool("\u{2212}", Msg::Zoom(false), Tone::Quiet)
        .tool("+", Msg::Zoom(true), Tone::Quiet);
    if files.writable(&path) {
        page.tool("Delete", Msg::Discard, Tone::Danger)
    } else {
        page
    }
}

/// The lines of the text that show, with the cursor while it is typed into.
fn text(editor: &Editor, typing: bool) -> Drawing<Msg> {
    let (doc, window) = (Rc::clone(&editor.doc), Rc::clone(&editor.window));
    let cursor = editor.cursor;
    Drawing::new(Height::Fill, move |paint: Paint| {
        let Paint {
            canvas,
            fonts,
            theme,
            area,
            ..
        } = paint;
        let font = &fonts.regular;
        let letter = sizedf(30.0);
        let measure = |c: char| font.width(c.encode_utf8(&mut [0; 4]), letter);
        let (left, right) = (sized(24), area.width.saturating_sub(sized(28)));
        let line = line_height() as i32;
        let room = (area.height / line_height()) as usize;
        let doc = doc.borrow();
        let mut window = window.borrow_mut();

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
        if typing && window.followed != Some(cursor) {
            let seen = lines
                .iter()
                .take(room.saturating_sub(1))
                .any(|l| l.start <= cursor && cursor <= l.end);
            if !seen {
                let at = doc.lines(cursor, 1, left, right, &measure);
                let mut top = at.first().map_or(0, |line| line.start);
                for _ in 0..room / 2 {
                    top = doc.line_before(top, left, right, &measure).unwrap_or(top);
                }
                window.top = top;
                window.down = 0;
                lines = doc.lines(top, room + 2, left, right, &measure);
            }
            window.followed = Some(cursor);
        }
        window.top = lines.first().map_or(0, |line| line.start);

        // The line with the cursor on it is the last shown that begins at or before it.
        let on = lines
            .iter()
            .rposition(|l| l.start <= cursor && cursor <= l.end);
        for (at, shown) in lines.iter().enumerate() {
            let Some(y) = (at as u32 * line_height()).checked_sub(window.down as u32) else {
                continue;
            };
            canvas.text(font, &shown.text, left, y, letter, theme.text);
            if on == Some(at) && typing {
                let x = shown
                    .ends
                    .iter()
                    .take_while(|(before, _)| *before < cursor)
                    .last()
                    .map_or(left, |&(_, x)| x);
                canvas.fill(Rect::new(x, y, sized(3), sized(38)), theme.accent);
            }
        }
        // How far through the text this is.
        let end = lines
            .iter()
            .take(room)
            .next_back()
            .map_or(0, |line| line.end);
        if window.top > 0 || end < doc.len() {
            let height = u64::from(area.height.saturating_sub(sized(80)));
            let y = (window.top * height / doc.len().max(1)) as u32;
            let thumb = Rect::new(
                area.width.saturating_sub(sized(14)),
                y,
                sized(10),
                sized(80),
            );
            canvas.round(thumb, sizedf(5.0), theme.muted, 160);
        }
        window.lines = lines;
    })
    .tap(Msg::TextTap)
    .drag(Msg::TextDrag)
}

fn editor(files: &Files, editor: &Editor) -> Page<Msg> {
    let mut page = Page::new(name(&editor.path));
    if files.typing {
        page = page.action("Done", Msg::Done).typing(true, Msg::Text);
    }
    if !editor.writable {
        page = page.note("Read only");
    } else if editor.unsaved {
        page = page.action("Save", Msg::Save);
    }
    page.drawing(text(editor, files.typing))
}

pub(super) fn page(files: &Files, open: &Opened) -> Page<Msg> {
    match open {
        Opened::Picture(view) => viewer(files, view),
        Opened::Text(text) => editor(files, text),
        Opened::Archive(path, names) => {
            let inside = Rc::clone(names);
            let page = Page::new(name(path)).note(items(names.len())).list(
                names.len(),
                false,
                move |at| design::item(inside[at].as_str()),
            );
            if files.writable(path) {
                page.tool("Extract here", Msg::Extract, Tone::Usual)
            } else {
                page
            }
        }
        Opened::Other(item) => Page::new(item.name.as_str())
            .empty("No preview for this file", "")
            .tool("Details", Msg::Details, Tone::Quiet),
    }
}
