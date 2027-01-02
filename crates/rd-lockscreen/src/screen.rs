//! The window and what a finger does to it.

use crate::pin::Pin;
use crate::ripple::Ripple;
use crate::view::{self, Key};
use rd_interfaces::audio::{self, Playback};
use rd_interfaces::lock::{Answer, PIN_DIGITS};
use rd_interfaces::window::{Event, Placement};
use rd_service::Error;
use rd_ui::notices::Notices;
use rd_ui::sheet::Sheet;
use rd_ui::theme::{self, Theme};
use rd_ui::{Canvas, Fonts, Window, screen_size, time};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// A finger that moves no further than this is still pressing.
fn slop() -> i32 {
    rd_interfaces::device::sized(20) as i32
}
/// What is playing, if there is something to go on with: a sound that has ended, as an
/// alarm, is not.
fn playback() -> Option<Playback> {
    let found =
        rd_service::connect(audio::NAME).and_then(|mut a| Ok(a.invoke::<audio::Status>(&())?));
    found
        .ok()
        .filter(|p| !p.title.is_empty() && (p.playing || p.position_ms < p.duration_ms))
}

/// Does what a button of the player says.
fn work(media: view::Media, playing: &Playback) -> Result<(), Error> {
    let mut service = rd_service::connect(audio::NAME)?;
    match media {
        view::Media::Toggle => service.invoke::<audio::Pause>(&playing.playing)?,
        view::Media::Next => service.invoke::<audio::Skip>(&true)?,
        view::Media::Previous => service.invoke::<audio::Skip>(&false)?,
    }
    println!("[LOCK] music {media:?}");
    Ok(())
}

/// Between pictures while something moves.
const FRAME: Duration = Duration::from_millis(16);

/// The digits typed so far, and what came of the last ones.
#[derive(Default)]
struct Entry {
    typed: String,
    said: String,
}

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
    /// What is playing, as the player shows it: its title, and whether it goes on.
    playing: Option<Playback>,
    /// What the picture shows, so that it is drawn again only when that changes.
    drawn: Option<(String, Theme)>,
    /// The keypad, once swiped up, on a device with a PIN.
    entry: Option<Entry>,
    secured: bool,
    unlocked: bool,
}

impl Screen {
    fn press(&mut self, key: Key, pin: &Mutex<Pin>) -> Result<(), Error> {
        let Some(entry) = &mut self.entry else {
            return Ok(());
        };
        match key {
            Key::Digit(digit) if entry.typed.len() < *PIN_DIGITS.end() => {
                entry.said.clear();
                entry.typed.push(digit);
            }
            Key::Digit(_) => {}
            Key::Delete => {
                entry.typed.pop();
            }
            Key::Enter => {
                let typed = std::mem::take(&mut entry.typed);
                let answer = pin
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .check(&typed, Instant::now())
                    .map_err(Error::from)?;
                match answer {
                    Answer::Done => self.unlocked = true,
                    Answer::Wrong => entry.said = "Wrong PIN".into(),
                    Answer::Wait(seconds) => {
                        entry.said = format!("Try again in {seconds} s");
                    }
                }
                println!(
                    "[LOCK] PIN {}",
                    if self.unlocked { "right" } else { "refused" }
                );
            }
        }
        self.drawn = None;
        Ok(())
    }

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
        match &self.entry {
            Some(entry) => {
                let digits = entry.typed.len();
                view::keypad(&mut canvas, &self.fonts, &self.theme, digits, &entry.said);
            }
            None => {
                let playing = self.playing.as_ref();
                view::lock(&mut canvas, &self.fonts, &self.theme, when, list, playing);
            }
        }
        if let Some(ripple) = &self.ripple {
            ripple.draw(&mut canvas, self.theme.text);
        }
        self.window.show(&canvas)?;
        self.drawn = Some((now, self.theme));
        Ok(())
    }

    fn handle(&mut self, event: Event, pin: &Mutex<Pin>) -> Result<(), Error> {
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
                if self.entry.is_some() {
                    if let Some(key) = view::key_at(x, y) {
                        self.press(key, pin)?;
                    }
                    return Ok(());
                }
                // A button of the player does its work, and starts no swipe.
                if let (Some(media), Some(playing)) = (view::media_at(x, y), &self.playing) {
                    work(media, playing)?;
                    return Ok(());
                }
                self.ripple = Some(Ripple::new(x, y));
                if !self.secured {
                    self.sheet.hold(y);
                }
            }
            Event::Button {
                y, pressed: false, ..
            } => {
                // With a PIN the screen stays where it is, so that nothing under it shows.
                let swiped = self.from.1 - y > rd_interfaces::device::sized(150) as i32;
                if self.secured && self.entry.is_none() && swiped {
                    self.entry = Some(Entry::default());
                    self.ripple = None;
                    self.drawn = None;
                }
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
                if !self.secured {
                    self.sheet.drag(y);
                }
            }
            _ => {}
        }
        Ok(())
    }
}

/// Locks: returns once the user has swiped the screen away, or typed the PIN.
pub fn show(pin: &Mutex<Pin>) -> Result<(), Error> {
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
        playing: playback(),
        drawn: None,
        entry: None,
        secured: pin.lock().unwrap_or_else(PoisonError::into_inner).set_up(),
        unlocked: false,
    };
    screen.draw()?;
    println!("[LOCK] locked");
    while !screen.sheet.gone() && !screen.unlocked {
        // Waits, up to a second, only while nothing is moving.
        let moving = screen.sheet.moving() || screen.ripple.is_some_and(|r| r.moving());
        let events = if moving {
            std::thread::sleep(FRAME);
            screen.window.poll_events()?
        } else {
            screen.window.next_events()?
        };
        for event in events {
            screen.handle(event, pin)?;
        }
        if let Some(shown) = screen.sheet.step() {
            screen.window.shift(shown - screen_size().1 as i32)?;
        }
        if screen.notices.refresh() {
            screen.drawn = None;
        }
        // How far it has got is not shown.
        let shown = |p: &Playback| (p.title.clone(), p.playing);
        let playing = playback();
        if playing.as_ref().map(shown) != screen.playing.as_ref().map(shown) {
            screen.drawn = None;
        }
        screen.playing = playing;
        screen.draw()?;
    }
    screen.window.close()?;
    println!("[LOCK] unlocked");
    Ok(())
}
