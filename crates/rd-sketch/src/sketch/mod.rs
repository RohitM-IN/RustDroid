//! The strokes and how they look. No I/O, so it can be tested.

mod paint;

pub use paint::{draw, draw_gallery, draw_segment, most_scroll, on_its_own, thumbnail};
use rd_sdk::sized;
use rd_ui::{Rect, rect};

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
            .as_chunks::<2>()
            .0
            .iter()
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

#[cfg(test)]
mod tests {
    use super::*;
    use rd_ui::{Canvas, Ink};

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
