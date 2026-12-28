//! Turning what the user does into taps, scrolling and typing.

use crate::screen::Screen;
use rd_interfaces::window::Event;
use rd_service::Error;
use rd_settings::scroll::Fling;
use rd_settings::view::Typed;
use std::convert::Infallible;
use std::time::{Duration, Instant};

/// A press that moves further than this scrolls instead of choosing.
const SLOP: i32 = 12;
/// Between pictures while the list is moving by itself.
const FRAME: Duration = Duration::from_millis(16);
/// A finger that rested this long before lifting does not fling.
const RESTED: Duration = Duration::from_millis(80);

/// A finger on the screen.
struct Press {
    x: i32,
    y: i32,
    /// How far the list was scrolled when it landed.
    start: u32,
    moved: bool,
    /// Where and when it was last seen, and how fast the list is going with it.
    last: (i32, Instant),
    speed: f32,
}

#[derive(Default)]
struct Touch {
    press: Option<Press>,
    /// The list moving by itself, and when it was last moved on.
    fling: Option<(Fling, Instant)>,
}

impl Touch {
    /// Waits for something to happen. While the list is moving, moves it on instead of
    /// waiting.
    fn events(&mut self, screen: &mut Screen) -> Result<Vec<Event>, Error> {
        let Some((fling, at)) = &mut self.fling else {
            if !screen.repeating() {
                return screen.window.next_events();
            }
            std::thread::sleep(FRAME);
            screen.repeat()?;
            return screen.window.poll_events();
        };
        std::thread::sleep(FRAME);
        let now = Instant::now();
        let (to, goes_on) = fling.step((now - *at).as_secs_f32(), screen.most());
        *at = now;
        screen.scroll_to(to)?;
        if !goes_on {
            self.fling = None;
            println!("[SETTINGS] at rest: {to}");
        }
        screen.window.poll_events()
    }

    fn landed(&mut self, screen: &mut Screen, x: i32, y: i32) -> Result<(), Error> {
        // Touching a moving list stops it, and chooses nothing.
        let stopped = self.fling.take().is_some();
        if screen.press_key(x, y)? {
            return Ok(());
        }
        self.press = Some(Press {
            x,
            y,
            start: screen.scroll,
            moved: stopped,
            last: (y, Instant::now()),
            speed: 0.0,
        });
        if !stopped {
            screen.pressed = screen.touched(x, y);
            screen.show()?;
        }
        Ok(())
    }

    fn dragged(&mut self, screen: &mut Screen, x: i32, y: i32) -> Result<(), Error> {
        let Some(press) = &mut self.press else {
            return Ok(());
        };
        press.moved |= (y - press.y).abs() > SLOP || (x - press.x).abs() > SLOP * 4;
        if !press.moved {
            return Ok(());
        }
        screen.pressed = None;
        let now = Instant::now();
        let seconds = (now - press.last.1).as_secs_f32().max(0.001);
        let speed = (press.last.0 - y) as f32 / seconds;
        // Smoothed, as single readings jump about.
        press.speed = press.speed * 0.4 + speed * 0.6;
        press.last = (y, now);
        let most = screen.most() as i32;
        let to = (press.start as i32 + press.y - y).clamp(0, most) as u32;
        screen.scroll_to(to)
    }

    fn lifted(&mut self, screen: &mut Screen, x: i32, y: i32) -> Result<(), Error> {
        if screen.release_key()? {
            return Ok(());
        }
        let Some(press) = self.press.take() else {
            return Ok(());
        };
        screen.pressed = None;
        if !press.moved {
            screen.tap(x, y)?;
            screen.show()?;
        } else if press.last.1.elapsed() < RESTED {
            self.fling =
                Fling::start(screen.scroll, press.speed).map(|fling| (fling, Instant::now()));
        }
        Ok(())
    }
}

/// What a key of a hardware keyboard types, by its Linux key code.
fn typed(code: u16) -> Option<Typed> {
    // The first code of each row of letters.
    let rows = [(16, "qwertyuiop"), (30, "asdfghjkl"), (44, "zxcvbnm")];
    match code {
        14 => Some(Typed::Delete),
        28 => Some(Typed::Enter),
        57 => Some(Typed::Char(' ')),
        _ => rows.iter().find_map(|(first, letters)| {
            let at = usize::from(code.checked_sub(*first)?);
            letters.chars().nth(at).map(Typed::Char)
        }),
    }
}

fn handle(screen: &mut Screen, touch: &mut Touch, event: Event) -> Result<(), Error> {
    match event {
        Event::Visible { visible: true, .. } => {
            // The figures may have changed since it was last seen.
            screen.refresh()?;
            println!("[SETTINGS] opened");
            screen.follow()?;
        }
        Event::Visible { visible: false, .. } => {
            *touch = Touch::default();
            screen.reset()?;
            println!("[SETTINGS] closed");
        }
        Event::Button {
            x,
            y,
            pressed: true,
            ..
        } => touch.landed(screen, x, y)?,
        Event::Motion { x, y, .. } => touch.dragged(screen, x, y)?,
        Event::Button {
            x,
            y,
            pressed: false,
            ..
        } => touch.lifted(screen, x, y)?,
        Event::Key { code, value, .. } => {
            // Zero is a key being let go.
            if value != 0
                && screen.searching()
                && let Some(key) = typed(code)
            {
                screen.key(key)?;
            }
        }
        Event::Restyle { .. } => screen.refresh()?,
        Event::Back { .. } => screen.go_back()?,
        Event::Focus { .. } | Event::Finger { .. } => {}
    }
    Ok(())
}

/// Opens the window and serves it until something fails.
pub fn session() -> Result<Infallible, Box<dyn std::error::Error>> {
    let mut screen = Screen::open()?;
    let mut touch = Touch::default();
    loop {
        let events = touch.events(&mut screen)?;
        let mut events = events.into_iter().peekable();
        while let Some(event) = events.next() {
            // Only where the finger is now is worth drawing: older places are behind it.
            if matches!(event, Event::Motion { .. })
                && matches!(events.peek(), Some(Event::Motion { .. }))
            {
                continue;
            }
            handle(&mut screen, &mut touch, event)?;
        }
    }
}
