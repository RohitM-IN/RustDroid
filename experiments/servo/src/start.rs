//! The start page: a search box, shortcuts to sites, and what was visited last. Drawn here
//! rather than by the engine, so that it is there at once and looks like the rest of the system.

use rd_sdk::{Rect, Screen, WIDTH};
use std::fs;

/// Where the sites last visited are kept.
const KEPT: &str = "/data/browser/recent";
const MOST: usize = 3;

#[derive(Clone, PartialEq)]
pub struct Site {
    title: String,
    url: String,
}

pub enum Choice {
    /// The search box was tapped.
    Search,
    Open(String),
}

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
const SITES: u32 = 828;

fn shortcut(at: usize) -> Rect {
    let (column, row) = (at as u32 % 4, at as u32 / 4);
    Rect::new(24 + column * 168, 544 + row * 160, 168, 150)
}

fn visit(at: usize) -> Rect {
    Rect::new(32, SITES + 84 + at as u32 * 112, 656, 100)
}

/// The site an address is at, without `www.`.
pub fn host(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    host.strip_prefix("www.").unwrap_or(host).to_owned()
}

pub fn read() -> Vec<Site> {
    let kept = fs::read_to_string(KEPT).unwrap_or_default();
    kept.lines()
        .filter_map(|line| line.split_once('\t'))
        .take(MOST)
        .map(|(url, title)| Site {
            url: url.into(),
            title: title.into(),
        })
        .collect()
}

/// Puts a page at the head of the list, and keeps the list.
pub fn remember(recent: &mut Vec<Site>, title: &str, url: &str) {
    let title: String = title.chars().filter(|c| !c.is_control()).collect();
    let title = if title.is_empty() { host(url) } else { title };
    let site = Site {
        title,
        url: url.into(),
    };
    if recent.first() == Some(&site) {
        return;
    }
    // One page may go by several addresses.
    recent.retain(|o| o.url != url && (o.title != site.title || host(&o.url) != host(url)));
    recent.insert(0, site);
    recent.truncate(MOST);
    let text: String = recent
        .iter()
        .map(|s| format!("{}\t{}\n", s.url, s.title))
        .collect();
    if let Err(error) = fs::write(KEPT, text) {
        println!("[BROWSER] cannot keep the recent sites: {error}");
    }
}

pub fn hit(x: i32, y: i32, recent: &[Site]) -> Option<Choice> {
    if SEARCH.contains(x, y) {
        return Some(Choice::Search);
    }
    let shortcut = (0..SHORTCUTS.len()).find(|&at| shortcut(at).contains(x, y));
    if let Some(at) = shortcut {
        return Some(Choice::Open(SHORTCUTS[at].1.into()));
    }
    let visited = (0..recent.len()).find(|&at| visit(at).contains(x, y));
    visited.map(|at| Choice::Open(recent[at].url.clone()))
}

fn fitted(font: &rd_sdk::Font, text: &str, size: f32, width: u32) -> String {
    let mut short = text.to_owned();
    while font.width(&short, size) > width && short.pop().is_some() {}
    short
}

pub fn draw(screen: &mut Screen, recent: &[Site]) {
    let theme = screen.theme;
    let fonts = screen.fonts;
    screen
        .canvas
        .fill(Rect::new(0, 144, WIDTH, 1120), theme.bottom);

    let mark = (WIDTH / 2, 264);
    screen.canvas.glow((360, 264), 190, theme.accent, 70);
    screen.canvas.monogram(mark, theme.text, theme.accent);
    screen.centred("RustDroid", 340, 40.0);

    screen
        .canvas
        .round(SEARCH, 52.0, theme.card, theme.card_alpha);
    let glass = (SEARCH.x + 56, SEARCH.y + 48);
    screen.canvas.circle(glass.0, glass.1, 17, theme.muted);
    screen.canvas.circle(glass.0, glass.1, 11, theme.bottom);
    let mut ink = rd_ui::Ink::new(WIDTH, rd_sdk::HEIGHT);
    let handle = (glass.0 as i32 + 12, glass.1 as i32 + 12);
    screen.canvas.line(
        &mut ink,
        handle,
        (handle.0 + 11, handle.1 + 11),
        3,
        theme.muted,
    );
    screen.canvas.text(
        &fonts.regular,
        "Search or enter address",
        SEARCH.x + 108,
        SEARCH.y + 34,
        30.0,
        theme.muted,
    );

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

    if !recent.is_empty() {
        screen.canvas.text(
            &fonts.semibold,
            "Recently visited",
            44,
            SITES + 40,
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
