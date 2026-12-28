//! The system's on-screen keyboard. The compositor shows it while a program asks to be typed
//! into, and passes what it types to that program.

#[cfg(target_os = "linux")]
fn main() {
    rd_ui::keep_running("KEYBOARD", linux::session)
}

#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(target_os = "linux")]
mod linux {
    use rd_interfaces::window::{
        BAR_HEIGHT, Event, KEYBOARD_HEADROOM, KEYBOARD_HEIGHT, Phase, Placement,
    };
    use rd_service::Error;
    use rd_ui::keyboard::{self, Keyboard};
    use rd_ui::theme::{self, Theme};
    use rd_ui::{Canvas, Fonts, Rect, SCREEN, Window};
    use std::convert::Infallible;
    use std::time::{Duration, Instant};

    /// Between looks while a key is held.
    const FRAME: Duration = Duration::from_millis(16);
    const TALL: u32 = KEYBOARD_HEADROOM + KEYBOARD_HEIGHT;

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
            let mut canvas = Canvas::new(SCREEN.0, TALL);
            let under = Rect::new(0, KEYBOARD_HEADROOM, SCREEN.0, KEYBOARD_HEIGHT);
            canvas.fill(under, self.theme.bottom);
            let card = (self.theme.card, self.theme.card_alpha);
            let look = self.keys.look();
            let top = KEYBOARD_HEADROOM;
            keyboard::draw(&mut canvas, &self.fonts, top, look, card, self.theme);
            self.keys.draw_touched(&mut canvas, &self.fonts, self.theme);
            let bubble = self.keys.bubble().map(|area| (area, 24.0));
            let solid: Vec<_> = [Some((under, 0.0)), bubble].into_iter().flatten().collect();
            canvas.keep_only(&solid);
            self.window.show(&canvas)
        }

        fn press(&mut self, x: i32, y: i32) -> Result<(), Error> {
            if let Some(typed) = self.keys.press(KEYBOARD_HEADROOM, x, y, Instant::now()) {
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
                y: SCREEN.1 - BAR_HEIGHT - TALL,
                width: SCREEN.0,
                height: TALL,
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
}
