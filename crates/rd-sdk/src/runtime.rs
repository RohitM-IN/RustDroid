//! What `run` does: the window, events and redrawing.

use crate::share::Sheet;
use crate::{Access, App, Permission, Rect, Screen, Storage, System};
use rd_common::{OS_NAME, OS_VERSION};
use rd_interfaces::permissions::{NETWORK_STATE, Request, STORAGE_INFO, State, Status};
use rd_interfaces::window::{Event, Phase, Placement};
use rd_interfaces::{apps, network, permissions, storage};
use rd_service::{Error, connect};
use rd_ui::keyboard::{self, Typed};
use rd_ui::scroll::Fling;
use rd_ui::theme::{self, Theme};
use rd_ui::{Canvas, Fonts, Window};
use std::convert::Infallible;
use std::time::{Duration, Instant};

/// A finger that moves further than this drags, and does not tap.
const SLOP: i32 = 16;
/// Between pictures while something moves or a key is held.
const FRAME: Duration = Duration::from_millis(16);
/// How long a finger rests before it is holding.
const HOLD: Duration = Duration::from_millis(500);
/// A finger that rested this long before lifting does not fling.
const RESTED: Duration = Duration::from_millis(80);
/// Where a fling counts from, so that it can go either way without reaching an end.
const MIDWAY: u32 = 1 << 20;

/// What the system can tell an application.
pub struct Device;

impl Device {
    fn state(permission: Permission, ask: bool) -> Result<State, Error> {
        let name = match permission {
            Permission::NetworkState => NETWORK_STATE,
            Permission::StorageInfo => STORAGE_INFO,
        }
        .to_owned();
        let mut service = connect(permissions::NAME)?;
        Ok(if ask {
            service.invoke::<Request>(&name)?
        } else {
            service.invoke::<Status>(&name)?
        })
    }

    fn read(permission: Permission, ask: bool) -> Access {
        match Self::state(permission, ask) {
            Ok(State::Granted | State::Once) => Access::Granted,
            Ok(State::Asking) => Access::Asking,
            Ok(State::Undecided) => Access::NotAsked,
            Ok(State::Denied) | Err(_) => Access::Refused,
        }
    }

    /// Where a permission stands, without asking anyone.
    pub fn access(&mut self, permission: Permission) -> Access {
        Self::read(permission, false)
    }

    /// Asks the user, if need be. Call when they do something that needs the permission, and
    /// while the result is `Asking`, look with [`Device::access`].
    pub fn ask(&mut self, permission: Permission) -> Access {
        Self::read(permission, true)
    }

    pub fn system(&mut self) -> System {
        let info = rustix::system::sysinfo();
        let name = rustix::system::uname();
        let unit = u64::from(info.mem_unit);
        System {
            os: format!("{OS_NAME} {OS_VERSION}"),
            kernel: name.release().to_string_lossy().into_owned(),
            arch: std::env::consts::ARCH.into(),
            processors: std::thread::available_parallelism().map_or(1, |n| n.get()),
            memory_total: info.totalram as u64 * unit,
            memory_free: info.freeram as u64 * unit,
            uptime: Duration::from_secs(info.uptime as u64),
        }
    }

    /// What this application keeps between runs.
    pub fn storage(&self) -> Storage {
        Storage::at("/data")
    }

    /// The folder applications share, for one whose manifest says `shared_files`.
    pub fn shared(&self) -> Option<Storage> {
        let shared = std::path::Path::new("/shared");
        shared.is_dir().then(|| Storage::at(shared))
    }

    /// Asks for `app` to be opened on a file in the shared folder or on the SD card. Only
    /// Files may.
    pub fn open_in(&mut self, app: &str, path: &str) -> bool {
        let asked = connect(apps::NAME).and_then(|mut apps| {
            Ok(apps.invoke::<apps::OpenFile>(&(app.to_owned(), path.to_owned()))?)
        });
        asked.is_ok()
    }

    /// The file this application was just opened on, given once.
    pub fn opened(&mut self) -> Option<std::path::PathBuf> {
        let found = connect(apps::NAME)
            .and_then(|mut apps| Ok(apps.invoke::<apps::TakeFile>(&())?))
            .ok()??;
        Some(found.into())
    }

    /// Puts text on the clipboard, as when the user asks for something to be copied. Only
    /// works while this application is the one in use.
    pub fn copy(&mut self, text: &str) -> bool {
        use rd_interfaces::window;
        let copied =
            connect(window::NAME).and_then(|mut w| Ok(w.invoke::<window::Copy>(&text.to_owned())?));
        copied.is_ok()
    }

    /// Offers text to other applications: the user chooses which, if any.
    pub fn share(&mut self, text: &str) {
        crate::share::ask(text);
    }

    /// The text another application just shared with this one, given once.
    pub fn received_text(&mut self) -> Option<String> {
        connect(apps::NAME)
            .and_then(|mut apps| Ok(apps.invoke::<apps::TakeText>(&())?))
            .ok()?
    }

    /// Every volume and the bytes free on it. `None` without [`Permission::StorageInfo`].
    pub fn volumes(&mut self) -> Option<Vec<(String, u64)>> {
        let found = connect(storage::NAME)
            .and_then(|mut c| Ok(c.invoke::<storage::Volumes>(&())?))
            .ok()?;
        Some(
            found
                .into_iter()
                .map(|v| (v.mount_point, v.available_bytes))
                .collect(),
        )
    }

    /// Bytes free for data. `None` without [`Permission::StorageInfo`].
    pub fn free_storage(&mut self) -> Option<u64> {
        let data = self.volumes()?.into_iter().find(|(at, _)| at == "/data")?;
        Some(data.1)
    }

    /// Every network interface and whether it is up, leaving out the machine talking to
    /// itself. `None` without [`Permission::NetworkState`].
    pub fn networks(&mut self) -> Option<Vec<(String, bool)>> {
        let found = connect(network::NAME)
            .and_then(|mut c| Ok(c.invoke::<network::Interfaces>(&())?))
            .ok()?;
        let others = found.into_iter().filter(|i| i.name != "lo");
        Some(others.map(|i| (i.name, i.up)).collect())
    }

    /// Whether a network is up. `None` without [`Permission::NetworkState`].
    pub fn online(&mut self) -> Option<bool> {
        Some(self.networks()?.iter().any(|(_, up)| *up))
    }
}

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

/// A finger on the screen that has not yet become a tap or a swipe.
#[derive(Clone, Copy)]
struct Finger {
    /// Where it landed.
    from: (i32, i32),
    /// Where it was last seen.
    last: (i32, i32),
    dragging: bool,
    /// Since when, until it has rested long enough to count as holding.
    resting: Option<Instant>,
    /// When it last moved, and how fast down the screen it was going.
    seen: Instant,
    speed: f32,
}

/// A drag that goes on by itself after the finger has left.
#[derive(Clone, Copy)]
struct Momentum {
    fling: Fling,
    at: u32,
    stepped: Instant,
}

/// A further finger on the screen.
#[derive(Clone, Copy)]
struct Second {
    id: u8,
    from: (i32, i32),
    at: (i32, i32),
    /// The two are moving a picture, rather than tapping each for itself.
    pinching: bool,
}

/// How far apart two fingers are, and the point half way between them.
fn spread(a: (i32, i32), b: (i32, i32)) -> (f32, (i32, i32)) {
    let apart = ((a.0 - b.0) as f32).hypot((a.1 - b.1) as f32);
    // Fingers nearly on top of each other would make any movement a huge zoom.
    (apart.max(48.0), ((a.0 + b.0) / 2, (a.1 + b.1) / 2))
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
        self.window.typing(typing)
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

    /// The two fingers are now here.
    fn pinched(&mut self, first: (i32, i32), second: (i32, i32)) {
        let Some(before) = self.second else { return };
        let (was, from) = spread(self.first, before.at);
        let (now, to) = spread(first, second);
        self.app.pinch(now / was, to.0, to.1);
        self.app.drag_across(to.0 - from.0);
        self.app.drag(to.1 - from.1);
    }

    /// A finger other than the first. It types on the keyboard, pinches where the application
    /// takes that, and otherwise taps. `true` if the picture changed.
    fn other(&mut self, id: u8, at: (i32, i32), phase: Phase) -> bool {
        let ours = self.second.filter(|s| s.id == id);
        match phase {
            Phase::Down if self.second.is_none() => {
                let pinching = self.app.pinches();
                if pinching {
                    // What the first finger was doing is over.
                    if std::mem::take(&mut self.grabbed) {
                        self.app
                            .release(self.first.0, self.first.1, &mut self.device);
                    }
                    self.finger = None;
                }
                self.second = Some(Second {
                    id,
                    from: at,
                    at,
                    pinching,
                });
                return true;
            }
            Phase::Move => {
                if let Some(second) = ours {
                    if second.pinching {
                        self.pinched(self.first, at);
                    }
                    self.second = Some(Second { at, ..second });
                }
            }
            Phase::Up => {
                if let Some(second) = ours {
                    self.second = None;
                    let (dx, dy) = (at.0 - second.from.0, at.1 - second.from.1);
                    let still = dx.abs() <= SLOP && dy.abs() <= SLOP;
                    if !second.pinching && still {
                        self.app.tap(at.0, at.1, &mut self.device);
                    }
                }
            }
            Phase::Down => {}
        }
        false
    }

    fn landed(&mut self, x: i32, y: i32) -> bool {
        if self.app.grab(x, y) {
            self.grabbed = true;
        } else {
            // A finger on what is still moving stops it, and is no tap.
            let stopped = self.momentum.take().is_some();
            self.finger = Some(Finger {
                from: (x, y),
                last: (x, y),
                dragging: stopped,
                resting: (!stopped).then(Instant::now),
                seen: Instant::now(),
                speed: 0.0,
            });
        }
        false
    }

    fn moved(&mut self, x: i32, y: i32) {
        if self.grabbed {
            self.app.slide(x, y, &mut self.device);
        }
        let Some(finger) = &mut self.finger else {
            return;
        };
        let (from, last) = (finger.from, finger.last);
        finger.dragging |= (y - from.1).abs() > SLOP || (x - from.0).abs() > SLOP * 4;
        if finger.dragging {
            finger.resting = None;
            finger.last = (x, y);
            let now = Instant::now();
            let seconds = (now - finger.seen).as_secs_f32().max(0.004);
            // Smoothed, single readings jump about.
            finger.speed = finger.speed * 0.4 + (y - last.1) as f32 / seconds * 0.6;
            finger.seen = now;
            self.app.drag_across(x - last.0);
            self.app.drag(y - last.1);
        }
    }

    fn lifted(&mut self, x: i32, y: i32) -> bool {
        if std::mem::take(&mut self.grabbed) {
            self.app.release(x, y, &mut self.device);
        } else if let Some(finger) = self.finger.take() {
            if finger.dragging {
                if finger.seen.elapsed() < RESTED {
                    let fling = Fling::start(MIDWAY, finger.speed);
                    self.momentum = fling.map(|fling| Momentum {
                        fling,
                        at: MIDWAY,
                        stepped: Instant::now(),
                    });
                }
                self.app.swiped(x - finger.from.0, y - finger.from.1);
            } else {
                self.app.tap(x, y, &mut self.device);
            }
        }
        false
    }

    /// What time alone brings about: a finger held still, and a key held down. `true` if the
    /// application took the hold.
    fn wait_out(&mut self) -> bool {
        if let Some(momentum) = &mut self.momentum {
            let now = Instant::now();
            let seconds = now.duration_since(momentum.stepped).as_secs_f32();
            let (at, moving) = momentum.fling.step(seconds, MIDWAY * 2);
            self.app.drag(at as i32 - momentum.at as i32);
            (momentum.at, momentum.stepped) = (at, now);
            if !moving || !self.visible {
                self.momentum = None;
            }
        }
        let mut held = false;
        if let Some(finger) = &mut self.finger
            && finger.resting.is_some_and(|since| since.elapsed() >= HOLD)
        {
            finger.resting = None;
            let (x, y) = finger.from;
            held = self.app.hold(x, y, &mut self.device);
            if held {
                self.finger = None;
            }
        }
        held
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
        crate::size::set(width, height.saturating_sub(window::BAR_HEIGHT));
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
