//! How a page of Settings looks. The list is a column of blocks; only those on screen are
//! drawn, and each is kept once drawn, so that a long page costs no more to scroll than a short
//! one.

use super::{Control, Icon, Row, Section};
use crate::SCREEN;
use rd_interfaces::window::BAR_HEIGHT;
use rd_ui::theme::Theme;
use rd_ui::{Canvas, Font, Fonts, Ink, Rect};
use std::collections::HashMap;

/// The window's height.
pub const HEIGHT: u32 = SCREEN.1 - BAR_HEIGHT;
/// The bar at the top, which stays; the list scrolls beneath it.
pub const BAR: u32 = 112;
pub const BACK: Rect = Rect::new(24, 16, 80, 80);
/// The search box in the bar of the search page.
const FIELD: Rect = Rect::new(120, 16, 576, 80);
/// Where the keyboard begins.
pub const KEYBOARD: u32 = HEIGHT - 4 * KEY_HEIGHT - 16;
const KEY_HEIGHT: u32 = 96;
const KEY_ROWS: [&str; 3] = ["qwertyuiop", "asdfghjkl", "zxcvbnm"];

const MARGIN: u32 = 24;
const WIDTH: u32 = SCREEN.0 - 2 * MARGIN;
const ROW: u32 = 112;
const ROW_WITH_BAR: u32 = 144;
/// Between rows of a group, and between groups.
const JOIN: u32 = 4;
const APART: u32 = 24;
/// Blocks kept drawn: several screens' worth.
const KEPT: usize = 48;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Block {
    /// The large title at the top of a page.
    Title(String),
    /// What opens search.
    SearchBar,
    Header(String),
    Row {
        row: Row,
        first: bool,
        last: bool,
    },
}

/// A block and where it is, from the top of the list.
#[derive(Debug)]
pub struct Placed {
    pub y: u32,
    pub height: u32,
    pub block: Block,
}

/// Puts a page's blocks in a column. `title` is absent on the search page.
pub fn layout(title: Option<&str>, search_bar: bool, sections: Vec<Section>) -> Vec<Placed> {
    let mut placed = Vec::new();
    let mut y = 0;
    let mut put = |y: &mut u32, height, block| {
        placed.push(Placed {
            y: *y,
            height,
            block,
        });
        *y += height;
    };
    if let Some(title) = title {
        put(&mut y, 128, Block::Title(title.into()));
    }
    if search_bar {
        put(&mut y, 96, Block::SearchBar);
        y += APART;
    }
    for section in sections {
        if !section.header.is_empty() {
            put(&mut y, 56, Block::Header(section.header));
        }
        let count = section.rows.len();
        for (at, row) in section.rows.into_iter().enumerate() {
            let height = if row.bar.is_some() { ROW_WITH_BAR } else { ROW };
            let block = Block::Row {
                row,
                first: at == 0,
                last: at + 1 == count,
            };
            put(&mut y, height, block);
            y += JOIN;
        }
        y += APART - JOIN;
    }
    placed
}

/// How tall the whole list is.
pub fn height(placed: &[Placed]) -> u32 {
    placed.last().map_or(0, |p| p.y + p.height + APART)
}

/// The blocks that show between `from` and `to` of the list.
pub fn visible(placed: &[Placed], from: u32, to: u32) -> &[Placed] {
    let start = placed.partition_point(|p| p.y + p.height <= from);
    let end = placed.partition_point(|p| p.y < to);
    &placed[start..end.max(start)]
}

/// The block under a point of the screen, when scrolled this far.
pub fn block_at(placed: &[Placed], x: i32, y: i32, scroll: u32, bottom: u32) -> Option<usize> {
    if !(BAR as i32..bottom as i32).contains(&y)
        || !(MARGIN as i32..(MARGIN + WIDTH) as i32).contains(&x)
    {
        return None;
    }
    let at = y as u32 - BAR + scroll;
    let index = placed.partition_point(|p| p.y + p.height <= at);
    placed.get(index).filter(|p| p.y <= at).map(|_| index)
}

/// What a key of the on-screen keyboard does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Letter(char),
    Space,
    Delete,
}

fn keys() -> impl Iterator<Item = (Rect, Key)> {
    let row = |at: u32| KEYBOARD + 8 + at * KEY_HEIGHT;
    let letters = (0..).zip(KEY_ROWS).flat_map(move |(line, letters)| {
        let left = (SCREEN.0 - letters.len() as u32 * 70) / 2;
        // The last row leaves room for the delete key.
        let left = if line == 2 { left - 45 } else { left };
        (0..).zip(letters.chars()).map(move |(at, letter)| {
            let area = Rect::new(left + at * 70 + 4, row(line) + 4, 62, KEY_HEIGHT - 8);
            (area, Key::Letter(letter))
        })
    });
    let delete = (Rect::new(564, row(2) + 4, 132, KEY_HEIGHT - 8), Key::Delete);
    let space = (Rect::new(180, row(3) + 4, 360, KEY_HEIGHT - 8), Key::Space);
    letters.chain([delete, space])
}

pub fn key_at(x: i32, y: i32) -> Option<Key> {
    keys()
        .find(|(area, _)| area.contains(x, y))
        .map(|(_, key)| key)
}

/// The colours of Settings: flat surfaces on a flat page.
#[derive(Clone, Copy)]
struct Colours {
    page: u32,
    card: u32,
    pressed: u32,
    theme: Theme,
}

/// `over` on `under`, `alpha` out of 255.
fn mix(under: u32, over: u32, alpha: u8) -> u32 {
    let (under, over) = (under.to_le_bytes(), over.to_le_bytes());
    let alpha = u32::from(alpha);
    let channel =
        |i: usize| ((u32::from(under[i]) * (255 - alpha) + u32::from(over[i]) * alpha) / 255) as u8;
    u32::from_le_bytes([channel(0), channel(1), channel(2), 0])
}

impl Colours {
    fn of(theme: Theme) -> Self {
        let card = mix(theme.bottom, theme.card, theme.card_alpha);
        Self {
            page: theme.bottom,
            card,
            pressed: mix(card, theme.text, 28),
            theme,
        }
    }
}

/// `text`, shortened with an ellipsis if it is wider than `width`.
fn fit(font: &Font, text: &str, size: f32, width: u32) -> String {
    if font.width(text, size) <= width {
        return text.into();
    }
    let mut short = text.to_owned();
    while short.pop().is_some() && font.width(&format!("{short}…"), size) > width {}
    format!("{short}…")
}

const WHITE: u32 = 0xFF_FFFF;

/// A picture in a coloured circle of radius 32 about `x`, `y`.
fn icon(canvas: &mut Canvas, fonts: &Fonts, icon: Icon, title: &str, x: u32, y: u32) {
    let colour = match icon {
        Icon::None => return,
        Icon::Network => 0x2F_7DD1,
        Icon::Apps => 0x2F_9E6B,
        Icon::Privacy => 0x7C_5CD6,
        Icon::Storage => 0xC2_417A,
        Icon::Display => 0xD9_5B35,
        Icon::About => 0x6A_6478,
        Icon::Letter(colour) => colour,
    };
    canvas.circle(x, y, 32, colour);
    let (width, height) = canvas.size();
    let mut ink = Ink::new(width, height);
    let (cx, cy) = (x as i32, y as i32);
    let mut line = |canvas: &mut Canvas, from: (i32, i32), to: (i32, i32)| {
        let at = |(dx, dy): (i32, i32)| (cx + dx, cy + dy);
        canvas.line(&mut ink, at(from), at(to), 2, WHITE);
    };
    match icon {
        Icon::None => {}
        Icon::Network => {
            canvas.circle(x, y + 12, 4, WHITE);
            for arc in [
                [(-9, 4), (-4, 0), (0, -1), (4, 0), (9, 4)],
                [(-16, -4), (-8, -11), (0, -13), (8, -11), (16, -4)],
            ] {
                for pair in arc.windows(2) {
                    line(canvas, pair[0], pair[1]);
                }
            }
        }
        Icon::Apps => {
            for (dx, dy) in [(0, 0), (18, 0), (0, 18), (18, 18)] {
                canvas.round(Rect::new(x - 15 + dx, y - 15 + dy, 12, 12), 3.0, WHITE, 255);
            }
        }
        Icon::Privacy => {
            let shield = [
                (0, -17),
                (14, -11),
                (12, 6),
                (0, 17),
                (-12, 6),
                (-14, -11),
                (0, -17),
            ];
            for pair in shield.windows(2) {
                line(canvas, pair[0], pair[1]);
            }
            line(canvas, (-6, 0), (-1, 5));
            line(canvas, (-1, 5), (7, -5));
        }
        Icon::Storage => {
            for top in [y - 14, y + 2] {
                canvas.round(Rect::new(x - 16, top, 32, 12), 4.0, WHITE, 255);
                canvas.circle(x + 9, top + 6, 2, colour);
            }
        }
        Icon::Display => {
            canvas.circle(x, y, 8, WHITE);
            for (dx, dy) in [(0, 1), (1, 0), (0, -1), (-1, 0)] {
                line(canvas, (dx * 13, dy * 13), (dx * 17, dy * 17));
            }
            for (dx, dy) in [(1, 1), (1, -1), (-1, 1), (-1, -1)] {
                line(canvas, (dx * 9, dy * 9), (dx * 12, dy * 12));
            }
        }
        Icon::About => {
            canvas.circle(x, y - 11, 4, WHITE);
            line(canvas, (0, -1), (0, 14));
        }
        Icon::Letter(_) => {
            let initial: String = title.chars().take(1).flat_map(char::to_uppercase).collect();
            let start = x - fonts.semibold.width(&initial, 30.0) / 2;
            canvas.text(&fonts.semibold, &initial, start, y - 19, 30.0, WHITE);
        }
    }
}

fn magnifier(canvas: &mut Canvas, x: u32, y: u32, colour: u32, behind: u32) {
    canvas.circle(x - 3, y - 3, 13, colour);
    canvas.circle(x - 3, y - 3, 9, behind);
    let (width, height) = canvas.size();
    let (x, y) = (x as i32, y as i32);
    canvas.line(
        &mut Ink::new(width, height),
        (x + 6, y + 6),
        (x + 13, y + 13),
        2,
        colour,
    );
}

/// A rectangle whose top and bottom corners may be rounded differently.
fn grouped(canvas: &mut Canvas, area: Rect, first: bool, last: bool, colour: u32) {
    let radius = |end| if end { 32.0 } else { 8.0 };
    // Each part reaches far enough past the middle to cover the other's rounded corners.
    let part = area.height / 2 + 32;
    canvas.round(
        Rect::new(area.x, area.y, area.width, part),
        radius(first),
        colour,
        255,
    );
    let low = Rect::new(area.x, area.y + area.height - part, area.width, part);
    canvas.round(low, radius(last), colour, 255);
}

fn draw_row(
    canvas: &mut Canvas,
    fonts: &Fonts,
    colours: Colours,
    row: &Row,
    (first, last): (bool, bool),
    pressed: bool,
) {
    let theme = colours.theme;
    let card = if pressed {
        colours.pressed
    } else {
        colours.card
    };
    let (_, height) = canvas.size();
    let area = Rect::new(0, 0, WIDTH, height);
    grouped(canvas, area, first, last, card);

    let mut left = 32;
    if row.icon != Icon::None {
        icon(canvas, fonts, row.icon, &row.title, 56, ROW / 2);
        left = 112;
    }
    let taken = if row.control == Control::None {
        24
    } else {
        136
    };
    let room = WIDTH - left - taken;
    let top = if row.subtitle.is_empty() { 36 } else { 18 };
    let title = fit(&fonts.regular, &row.title, 32.0, room);
    canvas.text(&fonts.regular, &title, left, top, 32.0, theme.text);
    let subtitle = fit(&fonts.regular, &row.subtitle, 24.0, room);
    canvas.text(&fonts.regular, &subtitle, left, 64, 24.0, theme.muted);

    let (right, middle) = (WIDTH - 64, ROW / 2);
    match row.control {
        Control::None => {}
        Control::Radio(chosen) => {
            let ring = if chosen { theme.accent } else { theme.muted };
            canvas.circle(right, middle, 22, ring);
            canvas.circle(right, middle, 18, card);
            if chosen {
                canvas.circle(right, middle, 11, theme.accent);
            }
        }
        Control::Switch(on) => {
            let track = Rect::new(right - 68, middle - 28, 100, 56);
            if on {
                canvas.round(track, 28.0, theme.accent, 255);
                canvas.circle(track.x + 72, middle, 22, theme.on_accent);
            } else {
                canvas.round(track, 28.0, theme.muted, 255);
                let inner = Rect::new(track.x + 4, track.y + 4, 92, 48);
                canvas.round(inner, 24.0, card, 255);
                canvas.circle(track.x + 28, middle, 14, theme.muted);
            }
        }
    }
    if let Some((used, total)) = row.bar {
        let width = WIDTH - 64;
        let filled = u128::from(used) * u128::from(width) / u128::from(total.max(1));
        let filled = (filled as u32).clamp(14, width);
        let track = Rect::new(32, 112, width, 14);
        canvas.round(track, 7.0, theme.muted, 60);
        canvas.round(Rect::new(32, 112, filled, 14), 7.0, theme.accent, 255);
    }
}

fn draw_block(
    fonts: &Fonts,
    colours: Colours,
    block: &Block,
    height: u32,
    pressed: bool,
) -> Canvas {
    let theme = colours.theme;
    let mut canvas = Canvas::new(WIDTH, height);
    canvas.fill(Rect::new(0, 0, WIDTH, height), colours.page);
    match block {
        Block::Title(title) => {
            let title = fit(&fonts.semibold, title, 56.0, WIDTH - 32);
            canvas.text(&fonts.semibold, &title, 16, 32, 56.0, theme.text);
        }
        Block::SearchBar => {
            let card = if pressed {
                colours.pressed
            } else {
                colours.card
            };
            canvas.round(Rect::new(0, 0, WIDTH, height), 48.0, card, 255);
            magnifier(&mut canvas, 52, height / 2, theme.muted, card);
            canvas.text(&fonts.regular, "Search settings", 92, 30, 30.0, theme.muted);
        }
        Block::Header(text) => {
            canvas.text(&fonts.semibold, text, 24, 12, 26.0, theme.accent);
        }
        Block::Row { row, first, last } => {
            draw_row(&mut canvas, fonts, colours, row, (*first, *last), pressed);
        }
    }
    canvas
}

/// The blocks already drawn.
#[derive(Default)]
pub struct Drawn(HashMap<(Block, bool, bool), Canvas>);

/// What is on screen besides the list.
pub struct Frame<'a> {
    pub placed: &'a [Placed],
    pub scroll: u32,
    /// The index of the block being pressed.
    pub pressed: Option<usize>,
    pub title: &'a str,
    pub back: bool,
    /// What has been typed, on the search page.
    pub query: Option<&'a str>,
}

impl Frame<'_> {
    /// Where the list ends.
    pub fn bottom(&self) -> u32 {
        if self.query.is_some() {
            KEYBOARD
        } else {
            HEIGHT
        }
    }

    /// How far the list can be scrolled.
    pub fn most(&self) -> u32 {
        height(self.placed).saturating_sub(self.bottom() - BAR)
    }

    pub fn draw(&self, canvas: &mut Canvas, fonts: &Fonts, theme: Theme, drawn: &mut Drawn) {
        let colours = Colours::of(theme);
        let bottom = self.bottom();
        canvas.fill(Rect::new(0, 0, SCREEN.0, HEIGHT), colours.page);

        let shown = visible(self.placed, self.scroll, self.scroll + bottom - BAR);
        if drawn.0.len() + shown.len() > KEPT {
            drawn.0.clear();
        }
        let first = self
            .placed
            .partition_point(|p| p.y + p.height <= self.scroll);
        for (index, placed) in (first..).zip(shown) {
            let pressed = self.pressed == Some(index);
            // The theme is light or dark, which `bottom` tells apart.
            let dark = theme == rd_ui::theme::DARK;
            let picture = drawn
                .0
                .entry((placed.block.clone(), dark, pressed))
                .or_insert_with(|| {
                    draw_block(fonts, colours, &placed.block, placed.height, pressed)
                });
            let y = BAR as i32 + placed.y as i32 - self.scroll as i32;
            canvas.blit(picture, MARGIN, y, BAR, bottom);
        }

        if self.back {
            canvas.round(BACK, 40.0, colours.card, 255);
            canvas.chevron_left(BACK, theme.text);
        }
        if let Some(query) = self.query {
            canvas.round(FIELD, 40.0, colours.card, 255);
            let (text, colour) = if query.is_empty() {
                ("Search settings", theme.muted)
            } else {
                (query, theme.text)
            };
            let text = fit(&fonts.regular, text, 32.0, FIELD.width - 64);
            canvas.text(&fonts.regular, &text, FIELD.x + 32, 38, 32.0, colour);
            keyboard(canvas, fonts, colours);
        } else if self.scroll > 80 {
            // The large title has gone under the bar.
            let title = fit(&fonts.semibold, self.title, 34.0, 520);
            canvas.text(&fonts.semibold, &title, 128, 36, 34.0, theme.text);
        }
    }
}

fn keyboard(canvas: &mut Canvas, fonts: &Fonts, colours: Colours) {
    let theme = colours.theme;
    for (area, key) in keys() {
        canvas.round(area, 16.0, colours.card, 255);
        let label = match key {
            Key::Letter(letter) => letter.to_string(),
            Key::Space => "space".into(),
            Key::Delete => "delete".into(),
        };
        let size = if label.len() == 1 { 34.0 } else { 26.0 };
        let x = area.x + area.width.saturating_sub(fonts.regular.width(&label, size)) / 2;
        canvas.text(&fonts.regular, &label, x, area.y + 24, size, theme.text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn long(rows: usize) -> Vec<Placed> {
        let rows = (0..rows)
            .map(|i| Row::new(format!("Setting {i}"), ""))
            .collect();
        layout(
            Some("Many"),
            false,
            vec![Section {
                header: String::new(),
                rows,
            }],
        )
    }

    #[test]
    fn only_what_is_on_screen_is_looked_at() {
        let placed = long(5000);
        for scroll in [0, 100_000, height(&placed) - 1200] {
            let shown = visible(&placed, scroll, scroll + 1200);
            assert!((1..14).contains(&shown.len()), "{}", shown.len());
        }
    }

    #[test]
    fn blocks_are_found_where_they_are_drawn() {
        let placed = long(20);
        let at = |y, scroll| block_at(&placed, 360, y, scroll, HEIGHT);
        // The title, then rows from 240.
        assert_eq!(at(150, 0), Some(0));
        assert_eq!(at(296, 0), Some(1));
        assert_eq!(at(412, 0), Some(2));
        assert_eq!(at(296, 116), Some(2));
        // Between rows, and under the bar.
        assert_eq!(at(353, 0), None);
        assert_eq!(at(50, 0), None);
        assert_eq!(key_at(39, KEYBOARD as i32 + 40), Some(Key::Letter('q')));
    }

    #[test]
    fn a_row_alone_has_straight_sides() {
        let mut canvas = Canvas::new(200, ROW);
        grouped(&mut canvas, Rect::new(0, 0, 200, ROW), true, true, WHITE);
        for y in 32..ROW - 32 {
            assert_eq!(canvas.colour_at(0, y), WHITE, "row {y}");
        }
    }
}
