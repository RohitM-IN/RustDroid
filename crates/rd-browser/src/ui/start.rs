//! The start page: a search box, shortcuts to sites, and what was visited last. Drawn here
//! rather than by the engine, so that it is there at once and looks like the rest of the system.

use super::PAGE_AREA;
use super::text::fitted;
use crate::address::host;
use crate::history::Site;
use rd_sdk::{Rect, Screen, WIDTH};
use rd_ui::Ink;

/// The name of a shortcut, its address and its colour.
const SHORTCUTS: [(&str, &str, u32); 8] = [
    ("DuckDuckGo", "duckduckgo.com", 0xDE_5833),
    ("Wikipedia", "en.m.wikipedia.org", 0x54_5C68),
    ("GitHub", "github.com", 0x2D_333B),
    ("YouTube", "m.youtube.com", 0xD9_2D20),
    ("Rust", "rust-lang.org", 0xB8_5C2E),
    ("Servo", "servo.org", 0x2F_6FE0),
    ("Hacker News", "news.ycombinator.com", 0xF2_6B1D),
    ("BBC News", "bbc.com/news", 0x9A_1B1E),
];

const SEARCH: Rect = Rect::new(40, 400, 640, 104);
/// Where the list of recent sites begins.
const RECENT: u32 = 828;

pub enum Choice {
    /// The search box was tapped.
    Search,
    Open(String),
}

fn shortcut(at: usize) -> Rect {
    let (column, row) = (at as u32 % 4, at as u32 / 4);
    Rect::new(24 + column * 168, 544 + row * 160, 168, 150)
}

fn visit(at: usize) -> Rect {
    Rect::new(32, RECENT + 84 + at as u32 * 112, 656, 100)
}

pub fn hit(x: i32, y: i32, recent: &[Site]) -> Option<Choice> {
    if SEARCH.contains(x, y) {
        return Some(Choice::Search);
    }
    if let Some(at) = (0..SHORTCUTS.len()).find(|&at| shortcut(at).contains(x, y)) {
        return Some(Choice::Open(SHORTCUTS[at].1.into()));
    }
    let visited = (0..recent.len()).find(|&at| visit(at).contains(x, y));
    visited.map(|at| Choice::Open(recent[at].url.clone()))
}

pub fn draw(screen: &mut Screen, recent: &[Site], ink: &mut Ink) {
    screen.canvas.fill(PAGE_AREA, screen.theme.bottom);
    draw_heading(screen);
    draw_search(screen, ink);
    draw_shortcuts(screen);
    draw_recent(screen, recent);
}

fn draw_heading(screen: &mut Screen) {
    let theme = screen.theme;
    screen.canvas.glow((360, 264), 190, theme.accent, 70);
    screen
        .canvas
        .monogram((WIDTH / 2, 264), theme.text, theme.accent);
    screen.centred("RustDroid", 340, 40.0);
}

fn draw_search(screen: &mut Screen, ink: &mut Ink) {
    let theme = screen.theme;
    screen
        .canvas
        .round(SEARCH, 52.0, theme.card, theme.card_alpha);

    // A magnifying glass.
    let glass = (SEARCH.x + 56, SEARCH.y + 48);
    screen.canvas.circle(glass.0, glass.1, 17, theme.muted);
    screen.canvas.circle(glass.0, glass.1, 11, theme.bottom);
    let handle = (glass.0 as i32 + 12, glass.1 as i32 + 12);
    let end = (handle.0 + 11, handle.1 + 11);
    ink.clear();
    screen.canvas.line(ink, handle, end, 3, theme.muted);

    screen.canvas.text(
        &screen.fonts.regular,
        "Search or enter address",
        SEARCH.x + 108,
        SEARCH.y + 34,
        30.0,
        theme.muted,
    );
}

fn draw_shortcuts(screen: &mut Screen) {
    let theme = screen.theme;
    let fonts = screen.fonts;
    for (at, (name, _, colour)) in SHORTCUTS.iter().enumerate() {
        let area = shortcut(at);
        let middle = area.x + area.width / 2;
        screen.canvas.circle(middle, area.y + 52, 48, *colour);
        let letter = &name[..1];
        let x = middle - fonts.semibold.width(letter, 40.0) / 2;
        screen
            .canvas
            .text(&fonts.semibold, letter, x, area.y + 28, 40.0, 0xFF_FFFF);
        let name = fitted(&fonts.regular, name, 22.0, area.width - 8);
        let x = middle - fonts.regular.width(&name, 22.0) / 2;
        screen
            .canvas
            .text(&fonts.regular, &name, x, area.y + 110, 22.0, theme.text);
    }
}

fn draw_recent(screen: &mut Screen, recent: &[Site]) {
    let theme = screen.theme;
    let fonts = screen.fonts;
    if !recent.is_empty() {
        screen.canvas.text(
            &fonts.semibold,
            "Recently visited",
            44,
            RECENT + 40,
            26.0,
            theme.muted,
        );
    }
    for (at, site) in recent.iter().enumerate() {
        let area = visit(at);
        screen.card(area);
        let title = fitted(&fonts.semibold, &site.title, 28.0, area.width - 64);
        screen
            .canvas
            .text(&fonts.semibold, &title, 64, area.y + 16, 28.0, theme.text);
        let at = fitted(&fonts.regular, &host(&site.url), 22.0, area.width - 64);
        screen
            .canvas
            .text(&fonts.regular, &at, 64, area.y + 58, 22.0, theme.muted);
    }
}
