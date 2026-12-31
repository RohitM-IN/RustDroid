//! What Sketch looks like: the paper with its tools, and the gallery.

use crate::app::{Kept, Message, Sketch};
use crate::sketch::{COLOURS, brushes, paint_small};
use rd_sdk::design::{Drawing, Height, Icon, Page, Tone, popup};
use rd_sdk::sized;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;

const BRUSHES: [&str; 3] = ["Fine", "Medium", "Bold"];

fn paper(sketch: &Sketch) -> Drawing<Message> {
    let (book, sheet) = (sketch.book.clone(), sketch.sheet.clone());
    Drawing::new(Height::Fill, move |paint| {
        sheet
            .borrow_mut()
            .show(&book.borrow().drawing, paint.canvas);
    })
    .touch(Message::Draw)
    .lifted(Message::Lift)
}

/// The colours side by side, the one in use ringed.
fn swatches(chosen: Option<usize>) -> Drawing<Message> {
    let mut hasher = DefaultHasher::new();
    ("swatches", chosen).hash(&mut hasher);
    Drawing::new(Height::Units(48), move |paint| {
        let (canvas, theme) = (paint.canvas, paint.theme);
        let room = paint.area.width / COLOURS.len() as u32;
        for (at, colour) in (0..).zip(COLOURS) {
            let (x, y) = (room * at + room / 2, paint.area.height / 2);
            if chosen == Some(at as usize) {
                canvas.circle(x, y, sized(44), theme.text);
                canvas.circle(x, y, sized(38), theme.bottom);
            }
            canvas.circle(x, y, sized(32), colour);
        }
    })
    .key(hasher.finish())
    .tap(|point| {
        let at = point.x.max(0) as u32 * COLOURS.len() as u32 / point.width.max(1);
        Message::Colour((at as usize).min(COLOURS.len() - 1))
    })
}

pub fn drawing(sketch: &Sketch) -> Page<Message> {
    let book = sketch.book.borrow();
    let drawing = &book.drawing;
    let used = (!drawing.erasing).then_some(drawing.colour);
    let tools = (0..brushes().len())
        .map(|at| {
            (
                BRUSHES[at].to_owned(),
                drawing.brush == at,
                Message::Brush(at),
            )
        })
        .chain([("Eraser".to_owned(), drawing.erasing, Message::Eraser)]);
    let menu = sketch.menu.then(|| {
        popup(Message::CloseMenu)
            .choice("New drawing", Message::New, Tone::Quiet)
            .choice("Export", Message::Export, Tone::Quiet)
            .choice("Clear", Message::Clear, Tone::Quiet)
    });
    Page::new("Sketch")
        .action("Drawings", Message::Gallery)
        .more(Message::Menu)
        .drawing(paper(sketch))
        .drawing(swatches(used))
        .chips(tools)
        .round(Icon::Undo, Message::Undo, Tone::Quiet)
        .round(Icon::Redo, Message::Redo, Tone::Quiet)
        .dialog(menu)
}

fn thumbnail(kept: &Kept) -> Drawing<Message> {
    let mut hasher = DefaultHasher::new();
    (kept.number, &kept.key).hash(&mut hasher);
    let (strokes, number) = (Rc::clone(&kept.strokes), kept.number);
    Drawing::new(Height::Units(232), move |paint| {
        paint_small(&strokes, paint.canvas);
    })
    .key(hasher.finish())
    .tap(move |_| Message::Open(number))
}

pub fn gallery(kept: &[Kept]) -> Page<Message> {
    let mut page = Page::new("Drawings").back(Message::CloseGallery).round(
        Icon::Add,
        Message::New,
        Tone::Usual,
    );
    if kept.is_empty() {
        return page.empty("No drawings", "Choose + to start one");
    }
    for pair in kept.chunks(2) {
        page = page.row(|mut row| {
            for drawing in pair {
                row = row.drawing(thumbnail(drawing));
            }
            if pair.len() < 2 {
                row = row.space(Height::Units(1));
            }
            row
        });
    }
    page
}
