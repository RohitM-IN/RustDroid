//! The strokes and how they look. No I/O, so it can be tested.

use rd_sdk::{sized, sizedf};
use rd_ui::theme::Theme;
use rd_ui::{Canvas, Fonts, Ink, Rect, across, rect, screen_size};

pub fn paper() -> Rect {
    rect(24, 168, 672, 970)
}
const PAPER_COLOUR: u32 = 0xFB_F8F4;

pub const COLOURS: [u32; 6] = [
    0x1C_1826, 0xE5_484D, 0xFF_8A3C, 0x2F_9E6B, 0x2F_7DD1, 0x7C_5CD6,
];
pub fn brushes() -> [u32; 3] {
    [4, 10, 22].map(sized)
}

pub fn gallery() -> Rect {
    rect(36, 56, 200, 72)
}
pub fn redo() -> Rect {
    rect(256, 56, 136, 72)
}
pub fn undo() -> Rect {
    rect(408, 56, 136, 72)
}
pub fn clear() -> Rect {
    rect(560, 56, 136, 72)
}

/// Where the button for a colour is.
pub fn swatch(index: u32) -> Rect {
    rect(36 + index * 112, 1162, 88, 88)
}

/// Where the button for a brush size is.
pub fn brush_button(index: u32) -> Rect {
    rect(36 + index * 165, 1270, 153, 76)
}

pub fn export() -> Rect {
    rect(280, 56, 160, 72)
}
pub fn eraser() -> Rect {
    brush_button(3)
}
/// In the gallery: starting another drawing.
pub fn new() -> Rect {
    rect(456, 56, 240, 72)
}

#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    Gallery,
    Undo,
    Redo,
    Clear,
    Eraser,
    Colour(usize),
    Brush(usize),
}

pub fn action_at(x: i32, y: i32) -> Option<Action> {
    let buttons = [
        (gallery(), Action::Gallery),
        (undo(), Action::Undo),
        (redo(), Action::Redo),
        (clear(), Action::Clear),
        (eraser(), Action::Eraser),
    ];
    if let Some((_, action)) = buttons.into_iter().find(|(area, _)| area.contains(x, y)) {
        return Some(action);
    }
    (0..COLOURS.len())
        .find(|&i| swatch(i as u32).contains(x, y))
        .map(Action::Colour)
        .or_else(|| {
            (0..brushes().len())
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
    pub erasing: bool,
    /// Strokes undone, to be put back.
    undone: Vec<Stroke>,
}

/// The nearest point where a dot of this radius stays on the paper.
fn on_paper((x, y): (i32, i32), radius: u32) -> (i32, i32) {
    let clamp = |v: i32, start: u32, length: u32| {
        v.clamp((start + radius) as i32, (start + length - radius) as i32)
    };
    (
        clamp(x, paper().x, paper().width),
        clamp(y, paper().y, paper().height),
    )
}

impl Drawing {
    pub fn begin(&mut self, at: (i32, i32)) {
        let radius = brushes()[self.brush];
        // Something new drawn leaves nothing to put back.
        self.undone.clear();
        let colour = if self.erasing {
            PAPER_COLOUR
        } else {
            COLOURS[self.colour]
        };
        self.strokes.push(Stroke {
            colour,
            radius,
            points: vec![on_paper(at, radius)],
        });
    }

    pub fn extend(&mut self, to: (i32, i32)) {
        if let Some(stroke) = self.strokes.last_mut() {
            stroke.points.push(on_paper(to, stroke.radius));
        }
    }

    pub fn undo(&mut self) {
        self.undone.extend(self.strokes.pop());
    }

    pub fn redo(&mut self) {
        self.strokes.extend(self.undone.pop());
    }

    /// Puts another picture in place of this one, keeping the pen.
    pub fn show(&mut self, strokes: Vec<Stroke>) {
        self.strokes = strokes;
        self.undone.clear();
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

/// One stroke a line: colour, radius, then each point.
pub fn encode(strokes: &[Stroke]) -> Vec<u8> {
    let line = |stroke: &Stroke| {
        let points: String = stroke
            .points
            .iter()
            .map(|(x, y)| format!(" {x} {y}"))
            .collect();
        format!("{} {}{points}\n", stroke.colour, stroke.radius)
    };
    strokes.iter().map(line).collect::<String>().into_bytes()
}

/// What [`encode`] wrote. Lines that make no sense are left out.
pub fn decode(bytes: &[u8]) -> Vec<Stroke> {
    let stroke = |line: &str| {
        let mut words = line.split(' ');
        let colour = words.next()?.parse().ok()?;
        let radius: u32 = words.next()?.parse().ok()?;
        if !brushes().contains(&radius) {
            return None;
        }
        let numbers: Vec<i32> = words.map(str::parse).collect::<Result<_, _>>().ok()?;
        let points: Vec<_> = numbers
            .chunks_exact(2)
            .map(|p| on_paper((p[0], p[1]), radius))
            .collect();
        (!points.is_empty()).then_some(Stroke {
            colour,
            radius,
            points,
        })
    };
    String::from_utf8_lossy(bytes)
        .lines()
        .filter_map(stroke)
        .collect()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_are_found_and_strokes_stay_on_the_paper() {
        assert_eq!(action_at(476, 92), Some(Action::Undo));
        assert_eq!(action_at(192, 1206), Some(Action::Colour(1)));
        assert_eq!(action_at(442, 1308), Some(Action::Brush(2)));
        assert_eq!(action_at(580, 1308), Some(Action::Eraser));
        assert_eq!(action_at(360, 600), None);

        let mut drawing = Drawing::default();
        drawing.begin((0, 0));
        drawing.extend((5000, 5000));
        assert_eq!(drawing.strokes[0].points, [(28, 172), (692, 1134)]);

        let mut canvas = Canvas::new(720, 1440);
        draw_segment(&mut canvas, &mut Ink::new(720, 1440), &drawing);
        assert_eq!(canvas.colour_at(360, 653), COLOURS[0]);
    }

    #[test]
    fn undone_strokes_come_back_until_something_new_is_drawn() {
        let mut drawing = Drawing::default();
        drawing.begin((100, 300));
        drawing.undo();
        assert!(drawing.strokes.is_empty());
        drawing.redo();
        assert_eq!(drawing.strokes.len(), 1);
        drawing.undo();
        drawing.begin((200, 400));
        drawing.redo();
        assert_eq!(drawing.strokes.len(), 1);
    }

    #[test]
    fn a_saved_drawing_is_read_back_and_damage_is_left_out() {
        let mut drawing = Drawing::default();
        drawing.begin((100, 300));
        drawing.extend((120, 330));
        drawing.erasing = true;
        drawing.begin((200, 400));
        let mut saved = encode(&drawing.strokes);
        saved.extend(b"nonsense\n1 4\n1 4000000000 5 5\n");
        let read = decode(&saved);
        assert_eq!(encode(&read), encode(&drawing.strokes));
        assert_eq!(read[1].colour, PAPER_COLOUR);
    }
}
