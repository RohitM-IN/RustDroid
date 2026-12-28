//! A web browser laid out as on a phone: the address at the top, the page, and a row of buttons
//! in reach of a thumb. Servo does the rest; see `engine`.

mod engine;
mod start;

use engine::{Engine, PAGE, View};
use rd_sdk::{App, Canvas, Device, Rect, Screen, Typed, WIDTH};
use rd_ui::Ink;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

/// Where the page begins, below the status bar and the address.
const TOP: u32 = 144;
const BOTTOM: u32 = TOP + PAGE.1;
const ADDRESS: Rect = Rect::new(24, 56, 672, 76);
/// The reload button, at the right end of the address.
const RELOAD: Rect = Rect::new(620, 56, 76, 76);
/// The buttons along the bottom: back, forward, home and tabs.
const BUTTONS: [Rect; 4] = [
    Rect::new(0, BOTTOM, 180, 104),
    Rect::new(180, BOTTOM, 180, 104),
    Rect::new(360, BOTTOM, 180, 104),
    Rect::new(540, BOTTOM, 180, 104),
];
const NEW_TAB: Rect = Rect::new(160, 1240, 400, 96);

/// Where a tab's card is in the list of tabs.
fn card(at: usize) -> Rect {
    let (column, row) = (at as u32 % 2, at as u32 / 2);
    Rect::new(32 + column * 344, 144 + row * 546, 312, 534)
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Page,
    Typing,
    Tabs,
}

/// How many tabs there is room to show.
const MOST: usize = 4;

#[derive(Clone)]
struct Browser {
    engine: Option<Rc<RefCell<Engine>>>,
    failed: String,
    view: View,
    mode: Mode,
    typed: String,
    /// The sites last visited, newest first.
    recent: Vec<start::Site>,
}

impl PartialEq for Browser {
    fn eq(&self, other: &Self) -> bool {
        self.engine.is_some() == other.engine.is_some()
            && self.failed == other.failed
            && self.view == other.view
            && self.mode == other.mode
            && self.typed == other.typed
            && self.recent == other.recent
    }
}

/// One of the simple drawings on the buttons, made of strokes about the middle of `area`.
fn draw_icon(canvas: &mut Canvas, area: Rect, strokes: &[&[(i32, i32)]], colour: u32) {
    let (width, height) = canvas.size();
    let mut ink = Ink::new(width, height);
    let middle = (
        (area.x + area.width / 2) as i32,
        (area.y + area.height / 2) as i32,
    );
    for stroke in strokes {
        ink.clear();
        for pair in stroke.windows(2) {
            let at = |p: (i32, i32)| (middle.0 + p.0, middle.1 + p.1);
            canvas.line(&mut ink, at(pair[0]), at(pair[1]), 3, colour);
        }
    }
}

const LEFT: &[&[(i32, i32)]] = &[&[(7, -18), (-11, 0), (7, 18)]];
const RIGHT: &[&[(i32, i32)]] = &[&[(-7, -18), (11, 0), (-7, 18)]];
const HOUSE: &[&[(i32, i32)]] = &[
    &[(-22, 0), (0, -20), (22, 0)],
    &[(-15, -5), (-15, 20), (15, 20), (15, -5)],
];
const AGAIN: &[&[(i32, i32)]] = &[
    &[
        (12, -8),
        (6, -13),
        (-3, -13),
        (-11, -7),
        (-13, 2),
        (-9, 10),
        (-1, 14),
        (8, 12),
        (13, 5),
    ],
    &[(13, -17), (13, -7), (3, -7)],
];
const CROSS: &[&[(i32, i32)]] = &[&[(-9, -9), (9, 9)], &[(9, -9), (-9, 9)]];

impl Browser {
    /// Whether the page in front is the browser's own start page.
    fn at_start(&self) -> bool {
        self.view.url.ends_with("/pages/home.html")
    }

    /// What the address shows while it is not being typed in.
    fn named(&self) -> String {
        if self.at_start() {
            String::new()
        } else if self.view.url.starts_with("http") {
            start::host(&self.view.url)
        } else {
            self.view.title.clone()
        }
    }

    fn typing_address(&mut self) {
        self.mode = Mode::Typing;
        self.typed.clear();
        println!("[BROWSER] typing");
    }

    /// Opens what was typed or chosen.
    fn go(&mut self, to: &str) {
        self.mode = Mode::Page;
        if let Some(engine) = &self.engine {
            engine.borrow_mut().load(engine::address(to));
        }
    }

    fn draw_tabs(&self, screen: &mut Screen) {
        let theme = screen.theme;
        screen.canvas.gradient(theme.top, theme.bottom);
        screen.title("Tabs");
        let Some(engine) = &self.engine else { return };
        let engine = engine.borrow();
        for at in 0..self.view.tabs.min(MOST) {
            let area = card(at);
            if at == self.view.front {
                let edge = Rect::new(area.x - 4, area.y - 4, area.width + 8, area.height + 8);
                screen.canvas.round(edge, 28.0, theme.accent, 255);
                screen.canvas.round(area, 24.0, theme.top, 255);
            } else {
                screen.card(area);
            }
            if let Some((small, title)) = engine.small(at) {
                screen
                    .canvas
                    .blit(&small, area.x, (area.y + 48) as i32, 0, BOTTOM);
                let font = &screen.fonts.semibold;
                let mut title = title;
                while font.width(&title, 22.0) > area.width - 72 && title.pop().is_some() {}
                screen
                    .canvas
                    .text(font, &title, area.x + 16, area.y + 12, 22.0, theme.text);
            }
            let close = Rect::new(area.x + area.width - 48, area.y, 48, 48);
            draw_icon(screen.canvas, close, CROSS, theme.text);
        }
        if self.view.tabs < MOST {
            screen.button(NEW_TAB, "New tab");
        }
    }
}

impl App for Browser {
    fn draw(&self, screen: &mut Screen) {
        let theme = screen.theme;
        if self.mode == Mode::Tabs {
            return self.draw_tabs(screen);
        }
        screen.canvas.fill(Rect::new(0, 0, WIDTH, TOP), theme.top);
        screen
            .canvas
            .fill(Rect::new(0, BOTTOM, WIDTH, 104), theme.bottom);
        match &self.engine {
            Some(_) if self.at_start() => start::draw(screen, &self.recent),
            Some(engine) => {
                let picture = engine.borrow().picture();
                screen.canvas.blit(&picture, 0, TOP as i32, TOP, BOTTOM);
            }
            None => {
                screen
                    .canvas
                    .fill(Rect::new(0, TOP, WIDTH, PAGE.1), theme.bottom);
                let shown = if self.failed.is_empty() {
                    "Starting…"
                } else {
                    &self.failed
                };
                screen.centred(shown, 640, 30.0);
            }
        }
        if self.mode == Mode::Typing {
            screen.field(ADDRESS, &self.typed, "Search or type a page", true);
        } else {
            screen.card(ADDRESS);
            let font = &screen.fonts.regular;
            let mut name = self.named();
            let hint = name.is_empty();
            if hint {
                name = "Search or type a page".into();
            }
            while font.width(&name, 30.0) > 520 && name.pop().is_some() {}
            let x = (WIDTH - font.width(&name, 30.0)) / 2;
            let colour = if hint { theme.muted } else { theme.text };
            screen.canvas.text(font, &name, x, 76, 30.0, colour);
            let icon = if self.view.loading { CROSS } else { AGAIN };
            draw_icon(screen.canvas, RELOAD, icon, theme.text);
        }
        if self.view.loading {
            screen
                .canvas
                .fill(Rect::new(0, TOP - 6, WIDTH * 2 / 3, 6), theme.accent);
        }
        let colour = |on: bool| if on { theme.text } else { theme.muted };
        draw_icon(screen.canvas, BUTTONS[0], LEFT, colour(self.view.back));
        draw_icon(screen.canvas, BUTTONS[1], RIGHT, colour(self.view.forward));
        draw_icon(screen.canvas, BUTTONS[2], HOUSE, theme.text);
        let square = Rect::new(BUTTONS[3].x + 68, BOTTOM + 30, 44, 44);
        screen.canvas.round(square, 12.0, theme.text, 255);
        let inner = Rect::new(square.x + 4, square.y + 4, 36, 36);
        screen.canvas.round(inner, 9.0, theme.bottom, 255);
        let count = self.view.tabs.to_string();
        let font = &screen.fonts.semibold;
        let x = square.x + (44 - font.width(&count, 24.0)) / 2;
        screen
            .canvas
            .text(font, &count, x, square.y + 8, 24.0, theme.text);
    }

    fn tap(&mut self, x: i32, y: i32, _device: &mut Device) {
        let Some(engine) = self.engine.clone() else {
            return;
        };
        if self.mode != Mode::Tabs && self.at_start() && (TOP..BOTTOM).contains(&(y as u32)) {
            match start::hit(x, y, &self.recent) {
                Some(start::Choice::Search) => self.typing_address(),
                Some(start::Choice::Open(url)) => self.go(&url),
                None => self.mode = Mode::Page,
            }
            return;
        }
        let mut engine = engine.borrow_mut();
        if self.mode == Mode::Tabs {
            for at in 0..self.view.tabs.min(MOST) {
                let area = card(at);
                if !area.contains(x, y) {
                    continue;
                }
                let close = Rect::new(area.x + area.width - 64, area.y, 64, 56);
                if close.contains(x, y) {
                    engine.close(at);
                    self.view = engine.spin();
                } else {
                    engine.choose(at);
                    self.mode = Mode::Page;
                }
                return;
            }
            if self.view.tabs < MOST && NEW_TAB.contains(x, y) {
                engine.open();
                self.mode = Mode::Page;
            }
        } else if BUTTONS[0].contains(x, y) {
            engine.back();
        } else if BUTTONS[1].contains(x, y) {
            engine.forward();
        } else if BUTTONS[2].contains(x, y) {
            self.mode = Mode::Page;
            engine.load(engine::address("home"));
        } else if BUTTONS[3].contains(x, y) {
            self.mode = Mode::Tabs;
            println!("[BROWSER] tab list");
        } else if ADDRESS.contains(x, y) {
            if self.mode == Mode::Typing {
                return;
            }
            if RELOAD.contains(x, y) {
                engine.reload();
            } else {
                drop(engine);
                self.typing_address();
            }
        } else if (TOP..BOTTOM).contains(&(y as u32)) {
            self.mode = Mode::Page;
            engine.tap(x, y - TOP as i32);
        }
    }

    fn drag(&mut self, dy: i32) {
        if self.mode == Mode::Page
            && !self.at_start()
            && let Some(engine) = &self.engine
        {
            engine.borrow_mut().scroll(dy);
        }
    }

    fn back(&mut self) -> bool {
        if self.mode != Mode::Page {
            self.mode = Mode::Page;
            return true;
        }
        if let Some(engine) = &self.engine
            && self.view.back
        {
            engine.borrow_mut().back();
            return true;
        }
        false
    }

    fn keyboard(&self) -> bool {
        self.mode == Mode::Typing || (self.mode == Mode::Page && self.view.field)
    }

    fn typed(&mut self, typed: Typed, _device: &mut Device) {
        if self.mode == Mode::Typing {
            match typed {
                Typed::Char(c) if self.typed.len() < 200 => self.typed.push(c),
                Typed::Delete => {
                    self.typed.pop();
                }
                Typed::Enter => {
                    let to = self.typed.clone();
                    self.go(&to);
                }
                _ => {}
            }
        } else if let Some(engine) = &self.engine {
            let mut engine = engine.borrow_mut();
            match typed {
                Typed::Char(c) => engine.character(c),
                Typed::Delete => engine.delete(),
                Typed::Enter => {
                    engine.enter();
                    engine.leave_field();
                }
                _ => {}
            }
        }
    }

    fn copy(&self) -> Option<String> {
        (self.mode == Mode::Typing).then(|| self.typed.clone())
    }

    fn every(&self) -> Option<Duration> {
        Some(Duration::from_millis(16))
    }

    fn update(&mut self, _device: &mut Device) {
        if let Some(engine) = &self.engine {
            self.view = engine.borrow_mut().spin();
            if !self.view.loading && self.view.url.starts_with("http") {
                start::remember(&mut self.recent, &self.view.title, &self.view.url);
            }
        }
    }

    /// The engine is large, so it is only started once the browser is first on screen.
    fn visibility(&mut self, visible: bool, _device: &mut Device) {
        if visible && self.engine.is_none() {
            match Engine::new() {
                Ok(engine) => self.engine = Some(engine),
                Err(error) => {
                    println!("[BROWSER] cannot start: {error}");
                    self.failed = "The browser could not start".into();
                }
            }
        }
    }
}

fn main() {
    rd_sdk::run(Browser {
        engine: None,
        failed: String::new(),
        view: View::default(),
        mode: Mode::Page,
        typed: String::new(),
        recent: start::read(),
    })
}
