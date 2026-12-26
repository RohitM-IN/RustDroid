//! The strokes and how they look. No I/O, so it can be tested.

use rd_ui::theme::DARK;
use rd_ui::{Canvas, Fonts, Ink, Rect};

pub const WIDTH: u32 = 720;
pub const HEIGHT: u32 = 1440;
pub const PAPER: Rect = Rect::new(24, 168, 672, 1040);
const PAPER_COLOUR: u32 = 0xFB_F8F4;

pub const COLOURS: [u32; 6] = [
    0x1C_1826, 0xE5_484D, 0xFF_8A3C, 0x2F_9E6B, 0x2F_7DD1, 0x7C_5CD6,
];
pub const BRUSHES: [u32; 3] = [4, 10, 22];

pub const BACK: Rect = Rect::new(24, 48, 88, 88);
pub const UNDO: Rect = Rect::new(408, 56, 136, 72);
pub const CLEAR: Rect = Rect::new(560, 56, 136, 72);

/// Where the button for a colour is.
pub const fn swatch(index: u32) -> Rect {
    Rect::new(36 + index * 112, 1232, 88, 88)
}

/// Where the button for a brush size is.
pub const fn brush_button(index: u32) -> Rect {
    Rect::new(36 + index * 220, 1340, 208, 76)
}

#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    Back,
    Undo,
    Clear,
    Colour(usize),
    Brush(usize),
}

pub fn action_at(x: i32, y: i32) -> Option<Action> {
    let buttons = [
        (BACK, Action::Back),
        (UNDO, Action::Undo),
        (CLEAR, Action::Clear),
    ];
    if let Some((_, action)) = buttons.into_iter().find(|(area, _)| area.contains(x, y)) {
        return Some(action);
    }
    (0..COLOURS.len())
        .find(|&i| swatch(i as u32).contains(x, y))
        .map(Action::Colour)
        .or_else(|| {
            (0..BRUSHES.len())
                .find(|&i| brush_button(i as u32).contains(x, y))
                .map(Action::Brush)
        })
}

pub struct Stroke {
    colour: u32,
    radius: u32,
    points: Vec<(i32, i32)>,
}

#[derive(Default)]
pub struct Drawing {
    pub strokes: Vec<Stroke>,
    /// Index into [`COLOURS`].
    pub colour: usize,
    /// Index into [`BRUSHES`].
    pub brush: usize,
}

/// The nearest point where a dot of this radius stays on the paper.
fn on_paper((x, y): (i32, i32), radius: u32) -> (i32, i32) {
    let clamp = |v: i32, start: u32, length: u32| {
        v.clamp((start + radius) as i32, (start + length - radius) as i32)
    };
    (
        clamp(x, PAPER.x, PAPER.width),
        clamp(y, PAPER.y, PAPER.height),
    )
}

impl Drawing {
    pub fn begin(&mut self, at: (i32, i32)) {
        let radius = BRUSHES[self.brush];
        self.strokes.push(Stroke {
            colour: COLOURS[self.colour],
            radius,
            points: vec![on_paper(at, radius)],
        });
    }

    pub fn extend(&mut self, to: (i32, i32)) {
        if let Some(stroke) = self.strokes.last_mut() {
            stroke.points.push(on_paper(to, stroke.radius));
        }
    }
}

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

fn button(canvas: &mut Canvas, fonts: &Fonts, area: Rect, label: &str) {
    canvas.round(area, 36.0, DARK.card, DARK.card_alpha);
    let x = area.x + (area.width - fonts.semibold.width(label, 28.0)) / 2;
    canvas.text(&fonts.semibold, label, x, area.y + 19, 28.0, DARK.text);
}

/// The whole screen.
pub fn draw(canvas: &mut Canvas, ink: &mut Ink, fonts: &Fonts, drawing: &Drawing) {
    canvas.gradient(DARK.top, DARK.bottom);

    canvas.round(BACK, 44.0, DARK.card, DARK.card_alpha);
    canvas.chevron_left(BACK, DARK.text);
    canvas.text(&fonts.semibold, "Sketch", 136, 66, 42.0, DARK.text);
    button(canvas, fonts, UNDO, "Undo");
    button(canvas, fonts, CLEAR, "Clear");

    canvas.shadow(PAPER, 36.0, 28, 90);
    canvas.round(PAPER, 36.0, PAPER_COLOUR, 255);
    if drawing.strokes.is_empty() {
        let hint = "Drag to draw";
        let x = (WIDTH - fonts.regular.width(hint, 30.0)) / 2;
        canvas.text(&fonts.regular, hint, x, 660, 30.0, 0xA8_A2B0);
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
        let (x, y) = (area.x + 44, area.y + 44);
        if index as usize == drawing.colour {
            canvas.circle(x, y, 44, DARK.text);
            canvas.circle(x, y, 38, DARK.bottom);
        }
        canvas.circle(x, y, 32, colour);
    }
    for (index, radius) in (0..).zip(BRUSHES) {
        let area = brush_button(index);
        let chosen = index as usize == drawing.brush;
        let (colour, alpha) = if chosen {
            (DARK.accent, 255)
        } else {
            (DARK.card, DARK.card_alpha)
        };
        canvas.round(area, 38.0, colour, alpha);
        let dot = if chosen { DARK.on_accent } else { DARK.text };
        canvas.circle(area.x + area.width / 2, area.y + 38, radius, dot);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_are_found_and_strokes_stay_on_the_paper() {
        assert_eq!(action_at(68, 92), Some(Action::Back));
        assert_eq!(action_at(192, 1276), Some(Action::Colour(1)));
        assert_eq!(action_at(580, 1378), Some(Action::Brush(2)));
        assert_eq!(action_at(360, 600), None);

        let mut drawing = Drawing::default();
        drawing.begin((0, 0));
        drawing.extend((5000, 5000));
        assert_eq!(drawing.strokes[0].points, [(28, 172), (692, 1204)]);

        let mut canvas = Canvas::new(WIDTH, HEIGHT);
        draw_segment(&mut canvas, &mut Ink::new(WIDTH, HEIGHT), &drawing);
        assert_eq!(canvas.colour_at(360, 688), COLOURS[0]);
    }
}
