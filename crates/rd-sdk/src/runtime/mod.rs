//! What `run` does: the window, events and redrawing. Fingers are seen to in `touch`.

mod touch;

use crate::share::Sheet;
use crate::{App, Device, Rect, Screen};
use rd_interfaces::apps;
use rd_interfaces::window::{Event, Placement};
use rd_service::{Error, connect};
use rd_ui::keyboard::{self, Typed};
use rd_ui::theme::{self, Theme};
use rd_ui::{Canvas, Fonts, Window};
use std::convert::Infallible;
use std::time::{Duration, Instant};
use touch::{Finger, Momentum, Second};

/// Between pictures while something moves or a key is held.
const FRAME: Duration = Duration::from_millis(16);
/// Allowed only to the application on screen.
fn go_home() {
    let home = connect(apps::NAME).and_then(|mut apps| Ok(apps.invoke::<apps::Home>(&())?));
    if let Err(error) = home {
        println!("[APP] cannot go home: {error}");
    }
}

/// Hands the application manager what to give back after the next start.
fn keep_state(state: Vec<u8>) {
    let kept = connect(apps::NAME).and_then(|mut apps| Ok(apps.invoke::<apps::SaveState>(&state)?));
    if let Err(error) = kept {
        println!("[APP] cannot keep its state: {error}");
    }
}

fn kept_state() -> Option<Vec<u8>> {
    let mut apps = connect(apps::NAME).ok()?;
    apps.invoke::<apps::TakeState>(&()).ok()?
}

/// The system's theme, or the default if it cannot be asked.
fn chosen_theme() -> Theme {
    theme::current().unwrap_or(theme::DARK)
}

/// One application on screen: its window, and what the user is doing to it.
struct Session<'a, A: App> {
    app: &'a mut A,
    fonts: &'a Fonts,
    window: Window,
    canvas: Canvas,
    device: Device,
    look: Theme,
    visible: bool,
    finger: Option<Finger>,
    /// Where the first finger is, for a gesture with a second.
    first: (i32, i32),
    second: Option<Second>,
    /// The application has taken hold of the finger, as for a slider.
    grabbed: bool,
    updated: Instant,
    momentum: Option<Momentum>,
    /// "Share with", while it is up over the application.
    sharing: Option<Sheet>,
}

impl<A: App> Session<'_, A> {
    fn draw(&mut self) -> Result<(), Error> {
        let (canvas, look) = (&mut self.canvas, self.look);
        canvas.gradient(look.top, look.bottom);
        let mut screen = Screen {
            canvas,
            fonts: self.fonts,
            theme: look,
        };
        self.app.draw(&mut screen);
        if let Some(sheet) = &self.sharing {
            sheet.draw(&mut screen);
        }
        self.window.show(canvas)?;
        let typing = self.sharing.is_none() && self.app.keyboard();
        self.window.typing_with(typing.then(|| self.app.keys()))
    }

    /// The events since the last time round, waiting for one if nothing is moving.
    fn events(&mut self) -> Result<Vec<Event>, Error> {
        let resting = self.finger.is_some_and(|f| f.resting.is_some());
        let moving =
            self.visible && (self.app.every().is_some() || self.momentum.is_some() || resting);
        if moving {
            std::thread::sleep(FRAME);
            self.window.poll_events()
        } else {
            self.window.next_events()
        }
    }

    /// Acts on an event. `true` if the picture changed in a way the application cannot show.
    fn handle(&mut self, event: Event) -> bool {
        if let Some(sheet) = &self.sharing {
            // While it is up, the application is not touched or typed into.
            match event {
                Event::Button {
                    x,
                    y,
                    pressed: false,
                    ..
                } => {
                    if sheet.tap(x, y) {
                        self.sharing = None;
                    }
                    return true;
                }
                Event::Back { .. } => {
                    self.sharing = None;
                    return true;
                }
                Event::Visible { visible: false, .. } => self.sharing = None,
                Event::Button { .. }
                | Event::Motion { .. }
                | Event::Finger { .. }
                | Event::Typed { .. }
                | Event::Key { .. } => return false,
                _ => {}
            }
        }
        match event {
            Event::Visible { visible, .. } => {
                self.visible = visible;
                self.app.visibility(visible, &mut self.device);
                if !visible {
                    keep_state(self.app.save().unwrap_or_default());
                }
                // It may have been changed while away.
                if visible {
                    self.look = chosen_theme();
                    return true;
                }
            }
            Event::Restyle { .. } => self.look = chosen_theme(),
            Event::Back { .. } => {
                if !self.app.back() {
                    go_home();
                }
            }
            Event::Button {
                x,
                y,
                pressed: true,
                ..
            } => {
                self.first = (x, y);
                return self.landed(x, y);
            }
            Event::Motion { x, y, .. } => {
                if let Some(second) = self.second.filter(|s| s.pinching) {
                    self.pinched((x, y), second.at);
                    self.first = (x, y);
                } else {
                    self.first = (x, y);
                    self.moved(x, y);
                }
            }
            Event::Finger {
                finger,
                x,
                y,
                phase,
                ..
            } => return self.other(finger, (x, y), phase),
            Event::Button {
                x,
                y,
                pressed: false,
                ..
            } => return self.lifted(x, y),
            Event::Typed { typed, .. } => self.typed(typed),
            _ => {}
        }
        false
    }

    /// A key of the keyboard. The clipboard's two are seen to here.
    fn typed(&mut self, typed: Typed) {
        match typed {
            Typed::Cut => {
                if let Some(text) = self.app.copy()
                    && self.window.copy(&text)
                {
                    self.app.typed(typed, &mut self.device);
                }
            }
            Typed::Copy => {
                if let Some(text) = self.app.copy() {
                    self.window.copy(&text);
                }
            }
            Typed::Paste => {
                let text = self.window.paste().unwrap_or_default();
                for typed in keyboard::pasted(&text, self.app.multiline()) {
                    self.app.typed(typed, &mut self.device);
                }
            }
            typed => self.app.typed(typed, &mut self.device),
        }
    }

    fn run(mut self) -> Result<Infallible, Error> {
        let mut redraw = true;
        loop {
            if redraw {
                self.draw()?;
            }
            let before = (self.app.clone(), self.look);
            let mut touched = false;
            let events = self.events()?;
            let idle = events.is_empty();
            for event in events {
                touched |= self.handle(event);
            }
            touched |= self.wait_out();
            if let Some(sheet) = Sheet::asked() {
                (self.sharing, self.finger, self.momentum) = (Some(sheet), None, None);
                touched = true;
            }
            let due = self
                .app
                .every()
                .is_none_or(|every| self.updated.elapsed() >= every);
            if self.visible && (!idle || due) {
                self.app.update(&mut self.device);
                self.updated = Instant::now();
            }
            redraw = touched || before != (self.app.clone(), self.look);
        }
    }
}

/// Learns how big the screen is: the application has all of it above the Home bar. Kept at
/// what it was if the system cannot say.
fn measure() {
    use rd_interfaces::window;
    let found = connect(window::NAME).and_then(|mut w| Ok(w.invoke::<window::Info>(&())?));
    if let Ok((width, height)) = found {
        crate::size::set(width, height.saturating_sub(window::bar_height()));
    }
}

fn session(app: &mut impl App, fonts: &Fonts) -> Result<Infallible, Error> {
    measure();
    let Rect { width, height, .. } = crate::area();
    let window = Window::open(Placement {
        x: 0,
        y: 0,
        width,
        height,
    })?;
    Session {
        app,
        fonts,
        window,
        canvas: Canvas::new(width, height),
        device: Device,
        look: chosen_theme(),
        visible: true,
        finger: None,
        first: (0, 0),
        second: None,
        grabbed: false,
        updated: Instant::now(),
        momentum: None,
        sharing: None,
    }
    .run()
}

/// Shows the application until the system ends it.
pub fn run(mut app: impl App) -> ! {
    let mut started = false;
    rd_ui::keep_running("APP", || -> Result<Infallible, Error> {
        let fonts = Fonts::load()?;
        if !started {
            app.start(&mut Device);
            if let Some(saved) = kept_state() {
                app.restore(&saved);
            }
            started = true;
        }
        session(&mut app, &fonts)
    })
}
