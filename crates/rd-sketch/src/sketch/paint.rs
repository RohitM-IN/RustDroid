//! Drawing the screen, the gallery and a picture on its own.

use super::*;
use rd_sdk::{sized, sizedf};
use rd_ui::theme::Theme;
use rd_ui::{Canvas, Fonts, Ink, across, screen_size};

/// Draws the newest part of the newest stroke. `ink` must be cleared when a stroke begins.
pub fn draw_segment(canvas: &mut Canvas, ink: &mut Ink, drawing: &Drawing) {
    let Some(stroke) = drawing.strokes.last() else {
        return;
    };
    let Some(&to) = stroke.points.last() else {
        return;
    };
    let from = stroke.points[stroke.points.len().saturating_sub(2)];
    canvas.line(ink, from, to, stroke.radius, stroke.colour);
}

/// The drawing alone, at the size of the paper.
pub fn on_its_own(drawing: &[Stroke]) -> Canvas {
    let mut canvas = Canvas::new(screen_size().0, screen_size().1);
    let mut ink = Ink::new(screen_size().0, screen_size().1);
    canvas.fill(paper(), PAPER_COLOUR);
    for stroke in drawing {
        ink.clear();
        let mut from = stroke.points[0];
        for &to in &stroke.points {
            canvas.line(&mut ink, from, to, stroke.radius, stroke.colour);
            from = to;
        }
    }
    canvas
}

/// Where the gallery shows the drawing at `index`, scrolled that far.
pub fn thumbnail(index: usize, scroll: u32) -> Option<Rect> {
    let y = (sized(168) + (index / 2) as u32 * sized(510)).checked_sub(scroll)?;
    let x = across(36 + (index % 2) as u32 * 336);
    (sized(150)..screen_size().1)
        .contains(&y)
        .then(|| Rect::new(x, y, sized(312), sized(450)))
}

/// The furthest the gallery of `count` drawings scrolls.
pub fn most_scroll(count: usize) -> u32 {
    (count.div_ceil(2) as u32 * sized(510)).saturating_sub(screen_size().1 - sized(240))
}

/// The drawings kept, each small.
pub fn draw_gallery(
    canvas: &mut Canvas,
    ink: &mut Ink,
    fonts: &Fonts,
    theme: &Theme,
    drawings: &[Vec<Stroke>],
    scroll: u32,
) {
    canvas.gradient(theme.top, theme.bottom);
    for (index, strokes) in drawings.iter().enumerate() {
        let Some(area) = thumbnail(index, scroll) else {
            continue;
        };
        canvas.round(area, sizedf(24.0), PAPER_COLOUR, 255);
        // From the paper's size to the thumbnail's.
        let small = |(x, y): (i32, i32)| {
            let scale = |v: i32, from: u32, to: u32, size: u32, paper: u32| {
                to as i32 + (v - from as i32) * size as i32 / paper as i32
            };
            (
                scale(x, paper().x, area.x, area.width, paper().width),
                scale(y, paper().y, area.y, area.height, paper().height),
            )
        };
        for stroke in strokes {
            ink.clear();
            let mut from = small(stroke.points[0]);
            for &point in &stroke.points {
                let to = small(point);
                canvas.line(
                    ink,
                    from,
                    to,
                    (stroke.radius / 2).max(sized(2)),
                    stroke.colour,
                );
                from = to;
            }
        }
    }
    if scroll == 0 {
        canvas.text(
            &fonts.semibold,
            "Drawings",
            across(36),
            sized(66),
            sizedf(42.0),
            theme.text,
        );
    }
    button(canvas, fonts, theme, new(), "New drawing");
    if scroll == 0 {
        button(canvas, fonts, theme, export(), "Export");
    }
}

fn button(canvas: &mut Canvas, fonts: &Fonts, theme: &Theme, area: Rect, label: &str) {
    canvas.round(area, sizedf(36.0), theme.card, theme.card_alpha);
    let x = area.x + (area.width - fonts.semibold.width(label, sizedf(28.0))) / 2;
    canvas.text(
        &fonts.semibold,
        label,
        x,
        area.y + sized(19),
        sizedf(28.0),
        theme.text,
    );
}

/// The whole screen.
pub fn draw(canvas: &mut Canvas, ink: &mut Ink, fonts: &Fonts, theme: &Theme, drawing: &Drawing) {
    canvas.gradient(theme.top, theme.bottom);

    button(canvas, fonts, theme, gallery(), "Drawings");
    button(canvas, fonts, theme, redo(), "Redo");
    button(canvas, fonts, theme, undo(), "Undo");
    button(canvas, fonts, theme, clear(), "Clear");

    canvas.shadow(paper(), sizedf(36.0), sized(28), 90);
    canvas.round(paper(), sizedf(36.0), PAPER_COLOUR, 255);
    if drawing.strokes.is_empty() {
        let hint = "Drag to draw";
        let x = (screen_size().0 - fonts.regular.width(hint, sizedf(30.0))) / 2;
        canvas.text(&fonts.regular, hint, x, sized(630), sizedf(30.0), 0xA8_A2B0);
    }
    for stroke in &drawing.strokes {
        ink.clear();
        let mut from = stroke.points[0];
        for &to in &stroke.points {
            canvas.line(ink, from, to, stroke.radius, stroke.colour);
            from = to;
        }
    }

    for (index, colour) in (0..).zip(COLOURS) {
        let area = swatch(index);
        let (x, y) = (area.x + sized(44), area.y + sized(44));
        if index as usize == drawing.colour && !drawing.erasing {
            canvas.circle(x, y, sized(44), theme.text);
            canvas.circle(x, y, sized(38), theme.bottom);
        }
        canvas.circle(x, y, sized(32), colour);
    }
    for (index, radius) in (0..).zip(brushes()) {
        let area = brush_button(index);
        let chosen = index as usize == drawing.brush;
        let (colour, alpha) = if chosen {
            (theme.accent, 255)
        } else {
            (theme.card, theme.card_alpha)
        };
        canvas.round(area, sizedf(38.0), colour, alpha);
        let dot = if chosen { theme.on_accent } else { theme.text };
        canvas.circle(area.x + area.width / 2, area.y + sized(38), radius, dot);
    }
    let (colour, alpha, text) = if drawing.erasing {
        (theme.accent, 255, theme.on_accent)
    } else {
        (theme.card, theme.card_alpha, theme.text)
    };
    canvas.round(eraser(), sizedf(38.0), colour, alpha);
    let x = eraser().x + (eraser().width - fonts.semibold.width("Eraser", sizedf(28.0))) / 2;
    canvas.text(
        &fonts.semibold,
        "Eraser",
        x,
        eraser().y + sized(21),
        sizedf(28.0),
        text,
    );
}
