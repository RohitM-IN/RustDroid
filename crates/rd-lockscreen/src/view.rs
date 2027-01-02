//! What the lock screen looks like.

use rd_interfaces::audio::Playback;
use rd_interfaces::device::{sized, sizedf};
use rd_interfaces::notifications::Notification;
use rd_ui::quick::Symbol;
use rd_ui::theme::Theme;
use rd_ui::{Canvas, Fonts, Ink, Rect, centred, notices, screen_size};

/// How many notifications there is room for.
const CARDS: usize = 3;

/// A button of the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Media {
    Previous,
    Toggle,
    Next,
}

/// Where the player is, below the notifications.
fn player_area() -> Rect {
    let width = screen_size().0.saturating_sub(sized(72));
    Rect::new(sized(36), sized(1008), width, sized(220))
}

fn button(media: Media) -> Rect {
    let area = player_area();
    let side = sized(96);
    let middle = area.x + area.width / 2 - side / 2;
    let x = match media {
        Media::Previous => middle - sized(160),
        Media::Toggle => middle,
        Media::Next => middle + sized(160),
    };
    Rect::new(x, area.y + sized(104), side, side)
}

/// The player's button at this place.
pub fn media_at(x: i32, y: i32) -> Option<Media> {
    [Media::Previous, Media::Toggle, Media::Next]
        .into_iter()
        .find(|&media| button(media).contains(x, y))
}

/// What is playing, with its buttons.
fn player(canvas: &mut Canvas, fonts: &Fonts, theme: &Theme, playing: &Playback) {
    let area = player_area();
    canvas.round(area, sizedf(40.0), theme.card, theme.card_alpha);
    let title: String = playing.title.chars().take(32).collect();
    let middle = screen_size().0 / 2;
    let (top, size) = (area.y + sized(32), sizedf(30.0));
    centred(
        canvas,
        &fonts.semibold,
        &title,
        middle,
        top,
        size,
        theme.text,
    );
    let (width, height) = canvas.size();
    let mut ink = Ink::new(width, height);
    let toggle = if playing.playing {
        Symbol::Pause
    } else {
        Symbol::Play
    };
    for (media, symbol) in [
        (Media::Previous, Symbol::Previous),
        (Media::Toggle, toggle),
        (Media::Next, Symbol::Next),
    ] {
        let at = button(media);
        let centre = (at.x + at.width / 2, at.y + at.height / 2);
        symbol.draw(canvas, &mut ink, centre, sized(56), theme.text);
    }
}

pub fn lock(
    canvas: &mut Canvas,
    fonts: &Fonts,
    theme: &Theme,
    (time, date): (&str, &str),
    shown: &[Notification],
    playing: Option<&Playback>,
) {
    canvas.gradient(theme.top, theme.bottom);
    for (at, notice) in shown.iter().take(CARDS).enumerate() {
        let top = sized(560) + at as u32 * notices::card_step();
        let width = screen_size().0.saturating_sub(sized(72));
        let area = Rect::new(sized(36), top, width, notices::card_height());
        notices::card(canvas, fonts, theme, area, 0, notice);
    }
    if let Some(playing) = playing {
        player(canvas, fonts, theme, playing);
    }
    let middle = screen_size().0 / 2;
    let mut line = |font, text: &str, y, size, colour| {
        centred(canvas, font, text, middle, y, sizedf(size), colour);
    };
    line(&fonts.semibold, time, sized(260), 144.0, theme.text);
    line(&fonts.regular, date, sized(440), 32.0, theme.muted);
    let hint = "Swipe up to unlock";
    line(
        &fonts.regular,
        hint,
        screen_size().1.saturating_sub(sized(120)),
        26.0,
        theme.muted,
    );
}

/// A key of the keypad.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Digit(char),
    Delete,
    Enter,
}

/// Row by row.
const KEYS: [(Key, &str); 12] = [
    (Key::Digit('1'), "1"),
    (Key::Digit('2'), "2"),
    (Key::Digit('3'), "3"),
    (Key::Digit('4'), "4"),
    (Key::Digit('5'), "5"),
    (Key::Digit('6'), "6"),
    (Key::Digit('7'), "7"),
    (Key::Digit('8'), "8"),
    (Key::Digit('9'), "9"),
    (Key::Delete, "Delete"),
    (Key::Digit('0'), "0"),
    (Key::Enter, "OK"),
];

fn area(at: usize) -> Rect {
    let (width, height, gap) = (sized(200), sized(120), sized(20));
    let left = screen_size().0.saturating_sub(3 * width + 2 * gap) / 2;
    let top = screen_size()
        .1
        .saturating_sub(4 * (height + gap) + sized(100));
    let (column, row) = (at as u32 % 3, at as u32 / 3);
    Rect::new(
        left + column * (width + gap),
        top + row * (height + gap),
        width,
        height,
    )
}

/// The key at a place on the screen.
pub fn key_at(x: i32, y: i32) -> Option<Key> {
    let at = (0..KEYS.len()).find(|&at| area(at).contains(x, y))?;
    Some(KEYS[at].0)
}

/// The screen asking for the PIN, of which `digits` have been typed.
pub fn keypad(canvas: &mut Canvas, fonts: &Fonts, theme: &Theme, digits: usize, said: &str) {
    canvas.gradient(theme.top, theme.bottom);
    let middle = screen_size().0 / 2;
    let title = "Enter PIN";
    centred(
        canvas,
        &fonts.semibold,
        title,
        middle,
        sized(260),
        sizedf(48.0),
        theme.text,
    );
    let (dot, step) = (sized(24), sized(44));
    let first = middle.saturating_sub((digits as u32 * step).saturating_sub(step - dot) / 2);
    for at in 0..digits as u32 {
        let place = Rect::new(first + at * step, sized(400), dot, dot);
        canvas.round(place, sizedf(12.0), theme.text, 255);
    }
    centred(
        canvas,
        &fonts.regular,
        said,
        middle,
        sized(490),
        sizedf(30.0),
        theme.muted,
    );
    for (at, (_, label)) in KEYS.iter().enumerate() {
        let key = area(at);
        canvas.round(key, sizedf(28.0), theme.muted, 45);
        centred(
            canvas,
            &fonts.semibold,
            label,
            key.x + key.width / 2,
            key.y + sized(38),
            sizedf(36.0),
            theme.text,
        );
    }
}
