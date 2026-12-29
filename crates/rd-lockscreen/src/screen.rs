//! The window and what a finger does to it.

use crate::ripple::Ripple;
use crate::view;
use rd_interfaces::window::{Event, Placement};
use rd_service::Error;
use rd_ui::notices::Notices;
use rd_ui::sheet::Sheet;
use rd_ui::theme::{self, Theme};
use rd_ui::{Canvas, Fonts, Window, screen_size, time};
use std::time::Duration;

/// A finger that moves no further than this is still pressing.
fn slop() -> i32 {
    rd_interfaces::device::sized(20) as i32
}
/// Between pictures while something moves.
const FRAME: Duration = Duration::from_millis(16);

struct Screen {
    fonts: Fonts,
    window: Window,
    theme: Theme,
    offset: i32,
    /// Covers the screen when it shows all of itself.
    sheet: Sheet,
    /// Where the finger now down began.
    from: (i32, i32),
    ripple: Option<Ripple>,
    notices: Notices,
    /// What the picture shows, so that it is drawn again only when that changes.
    drawn: Option<(String, Theme)>,
}

impl Screen {
    fn draw(&mut self) -> Result<(), Error> {
        if self.ripple.is_some_and(|r| r.gone()) {
            self.ripple = None;
            self.drawn = None;
        }
        let (now, date) = time::now(self.offset);
        let same = self
            .drawn
            .as_ref()
            .is_some_and(|(then, look)| *then == now && *look == self.theme);
        if same && self.ripple.is_none() {
            return Ok(());
        }
        let mut canvas = Canvas::new(screen_size().0, screen_size().1);
        let when = (now.as_str(), date.as_str());
        let list = &self.notices.list;
        view::lock(&mut canvas, &self.fonts, &self.theme, when, list);
        if let Some(ripple) = &self.ripple {
            ripple.draw(&mut canvas, self.theme.text);
        }
        self.window.show(&canvas)?;
        self.drawn = Some((now, self.theme));
        Ok(())
    }

    fn handle(&mut self, event: Event) -> Result<(), Error> {
        match event {
            Event::Restyle { .. } => {
                self.theme = theme::current()?;
                self.offset = time::offset();
                self.drawn = None;
            }
            Event::Button {
                x,
                y,
                pressed: true,
                ..
            } => {
                self.from = (x, y);
                self.ripple = Some(Ripple::new(x, y));
                self.sheet.hold(y);
            }
            Event::Button { pressed: false, .. } => {
                if let Some(ripple) = &mut self.ripple {
                    ripple.lift();
                }
                self.sheet.release();
            }
            Event::Motion { x, y, .. } => {
                let swiping = (x - self.from.0).abs() > slop() || (y - self.from.1).abs() > slop();
                // It is a swipe, so nothing is being pressed.
                if swiping && self.ripple.take().is_some() {
                    self.drawn = None;
                }
                self.sheet.drag(y);
            }
            _ => {}
        }
        Ok(())
    }
}

/// Locks: returns once the user has swiped the screen away.
pub fn show() -> Result<(), Error> {
    let fonts = Fonts::load().map_err(Error::from)?;
    let theme = theme::current()?;
    let window = Window::open(Placement {
        x: 0,
        y: 0,
        width: screen_size().0,
        height: screen_size().1,
    })?;
    let mut screen = Screen {
        fonts,
        window,
        theme,
        offset: time::offset(),
        sheet: Sheet::covering(screen_size().1 as f32),
        from: (0, 0),
        ripple: None,
        notices: Notices::default(),
        drawn: None,
    };
    screen.draw()?;
    println!("[LOCK] locked");
    while !screen.sheet.gone() {
        // Waits, up to a second, only while nothing is moving.
        let moving = screen.sheet.moving() || screen.ripple.is_some_and(|r| r.moving());
        let events = if moving {
            std::thread::sleep(FRAME);
            screen.window.poll_events()?
        } else {
            screen.window.next_events()?
        };
        for event in events {
            screen.handle(event)?;
        }
        if let Some(shown) = screen.sheet.step() {
            screen.window.shift(shown - screen_size().1 as i32)?;
        }
        if screen.notices.refresh() {
            screen.drawn = None;
        }
        screen.draw()?;
    }
    screen.window.close()?;
    println!("[LOCK] unlocked");
    Ok(())
}
