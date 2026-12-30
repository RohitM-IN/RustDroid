//! The keyboard window and what its keys send.

use rd_interfaces::window::{
    Event, Phase, Placement, bar_height, keyboard_headroom, keyboard_height,
};
use rd_service::Error;
use rd_ui::keyboard::{self, Keyboard};
use rd_ui::theme::{self, Theme};
use rd_ui::{Canvas, Fonts, Rect, Window, screen_size};
use std::convert::Infallible;
use std::time::{Duration, Instant};

/// Between looks while a key is held.
const FRAME: Duration = Duration::from_millis(16);
/// The keys and the room above them.
fn tall() -> u32 {
    keyboard_headroom() + keyboard_height()
}

struct Board {
    fonts: Fonts,
    theme: Theme,
    window: Window,
    keys: Keyboard,
    /// The further finger now typing.
    second: Option<u8>,
}

impl Board {
    fn draw(&mut self) -> Result<(), Error> {
        let mut canvas = Canvas::new(screen_size().0, tall());
        let under = Rect::new(0, keyboard_headroom(), screen_size().0, keyboard_height());
        canvas.fill(under, self.theme.bottom);
        let card = (self.theme.card, self.theme.card_alpha);
        let look = self.keys.look();
        let top = keyboard_headroom();
        keyboard::draw(&mut canvas, &self.fonts, top, look, card, self.theme);
        self.keys.draw_touched(&mut canvas, &self.fonts, self.theme);
        let bubble = self
            .keys
            .bubble()
            .map(|area| (area, rd_interfaces::device::sizedf(24.0)));
        let solid: Vec<_> = [Some((under, 0.0)), bubble].into_iter().flatten().collect();
        canvas.keep_only(&solid);
        self.window.show(&canvas)
    }

    fn press(&mut self, x: i32, y: i32) -> Result<(), Error> {
        if let Some(typed) = self.keys.press(keyboard_headroom(), x, y, Instant::now()) {
            self.window.type_key(typed)?;
        }
        Ok(())
    }

    /// `true` if the picture changed.
    fn handle(&mut self, event: Event) -> Result<bool, Error> {
        match event {
            Event::Button {
                x,
                y,
                pressed: true,
                ..
            } => self.press(x, y)?,
            Event::Button { pressed: false, .. } => self.keys.release(),
            // Typing with two thumbs: the next key comes down before the last is up.
            Event::Finger {
                finger,
                x,
                y,
                phase: Phase::Down,
                ..
            } => {
                self.second = Some(finger);
                self.keys.release();
                self.press(x, y)?;
            }
            Event::Finger {
                finger,
                phase: Phase::Up,
                ..
            } if self.second == Some(finger) => self.keys.release(),
            // Each time it comes up it starts on small letters.
            Event::Visible { .. } => (self.keys, self.second) = (Keyboard::default(), None),
            Event::Layout { keys, .. } => {
                (self.keys, self.second) = (Keyboard::for_keys(keys), None);
            }
            Event::Restyle { .. } => self.theme = theme::current()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
}

pub fn session() -> Result<Infallible, Error> {
    let mut board = Board {
        fonts: Fonts::load().map_err(Error::from)?,
        theme: theme::current()?,
        window: Window::open(Placement {
            x: 0,
            y: screen_size().1 - bar_height() - tall(),
            width: screen_size().0,
            height: tall(),
        })?,
        keys: Keyboard::default(),
        second: None,
    };
    board.draw()?;
    println!("[KEYBOARD] ready");
    loop {
        let events = if board.keys.repeating() {
            std::thread::sleep(FRAME);
            board.window.poll_events()?
        } else {
            board.window.next_events()?
        };
        let mut changed = false;
        for event in events {
            changed |= board.handle(event)?;
        }
        if let Some(typed) = board.keys.repeat(Instant::now()) {
            board.window.type_key(typed)?;
        }
        if changed {
            board.draw()?;
        }
    }
}
