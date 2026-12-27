//! What `run` does: the window, events and redrawing.

use crate::{Access, App, HEIGHT, KEYBOARD, Permission, Screen, Storage, System, WIDTH};
use rd_common::{OS_NAME, OS_VERSION};
use rd_interfaces::permissions::{NETWORK_STATE, Request, STORAGE_INFO, State, Status};
use rd_interfaces::window::{Event, Placement};
use rd_interfaces::{apps, network, permissions, storage};
use rd_service::{Error, connect};
use rd_ui::keyboard::{self, Keyboard};
use rd_ui::theme::{self, Theme};
use rd_ui::{Canvas, Fonts, Rect, Window};
use std::convert::Infallible;
use std::time::{Duration, Instant};

/// A finger that moves further than this drags, and does not tap.
const SLOP: i32 = 16;
/// Between pictures while something moves or a key is held.
const FRAME: Duration = Duration::from_millis(16);
/// How long a finger rests before it is holding.
const HOLD: Duration = Duration::from_millis(500);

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

/// The system's theme, or the default if it cannot be asked.
fn chosen_theme() -> Theme {
    theme::current().unwrap_or(theme::DARK)
}

fn session(app: &mut impl App, fonts: &Fonts) -> Result<Infallible, Error> {
    let mut canvas = Canvas::new(WIDTH, HEIGHT);
    let mut window = Window::open(Placement {
        x: 0,
        y: 0,
        width: WIDTH,
        height: HEIGHT,
    })?;
    let mut device = Device;
    let mut look = chosen_theme();
    let mut visible = true;
    let mut redraw = true;
    let mut keys = Keyboard::default();
    // Where the finger landed, where it was last, and whether it has become a drag.
    let mut finger: Option<(i32, i32, i32, bool)> = None;
    // Where and when, until the finger has rested long enough to count as holding.
    let mut pressed: Option<(i32, i32, Instant)> = None;
    let mut across = 0;
    let mut grabbed = false;
    let mut updated = Instant::now();
    loop {
        if redraw {
            canvas.gradient(look.top, look.bottom);
            app.draw(&mut Screen {
                canvas: &mut canvas,
                fonts,
                theme: look,
            });
            if app.keyboard() {
                canvas.fill(Rect::new(0, KEYBOARD, WIDTH, keyboard::HEIGHT), look.bottom);
                let card = (look.card, look.card_alpha);
                keyboard::draw(&mut canvas, fonts, KEYBOARD, keys.look(), card, look);
                keys.draw_touched(&mut canvas, fonts, look);
            }
            window.show(&canvas)?;
        }
        let before = (app.clone(), look);
        let mut touched = false;
        let moving = visible && (app.every().is_some() || keys.repeating() || pressed.is_some());
        let events = if moving {
            std::thread::sleep(FRAME);
            window.poll_events()?
        } else {
            window.next_events()?
        };
        let idle = events.is_empty();
        for event in events {
            match event {
                Event::Visible { visible: now, .. } => {
                    visible = now;
                    // It may have been changed while away.
                    if now {
                        look = chosen_theme();
                        touched = true;
                    }
                }
                Event::Restyle { .. } => look = chosen_theme(),
                Event::Back { .. } => {
                    if !app.back() {
                        go_home();
                    }
                }
                Event::Button {
                    x,
                    y,
                    pressed: true,
                    ..
                } => {
                    if app.keyboard() && y >= KEYBOARD as i32 {
                        if let Some(typed) = keys.press(KEYBOARD, x, y, Instant::now()) {
                            app.typed(typed, &mut device);
                        }
                        touched = true;
                    } else if app.grab(x, y) {
                        grabbed = true;
                    } else {
                        finger = Some((x, y, y, false));
                        pressed = Some((x, y, Instant::now()));
                        across = x;
                    }
                }
                Event::Motion { x, y, .. } => {
                    if grabbed {
                        app.slide(x, y, &mut device);
                    }
                    if let Some((from_x, from_y, last, dragging)) = &mut finger {
                        *dragging |= (y - *from_y).abs() > SLOP || (x - *from_x).abs() > SLOP * 4;
                        if *dragging {
                            app.drag_across(x - across);
                            across = x;
                            app.drag(y - *last);
                            *last = y;
                        }
                    }
                }
                Event::Button {
                    x,
                    y,
                    pressed: false,
                    ..
                } => {
                    if std::mem::take(&mut grabbed) {
                        app.release(x, y, &mut device);
                    } else if keys.touched() {
                        keys.release();
                        touched = true;
                    } else {
                        match finger.take() {
                            Some((.., false)) => app.tap(x, y, &mut device),
                            Some((from_x, from_y, ..)) => app.swiped(x - from_x, y - from_y),
                            None => {}
                        }
                    }
                }
                _ => {}
            }
        }
        match (finger, pressed) {
            (Some((.., false)), Some((x, y, since))) if since.elapsed() >= HOLD => {
                pressed = None;
                if app.hold(x, y, &mut device) {
                    finger = None;
                    touched = true;
                }
            }
            (Some((.., false)), _) => {}
            _ => pressed = None,
        }
        if let Some(typed) = keys.repeat(Instant::now()) {
            app.typed(typed, &mut device);
        }
        let due = app.every().is_none_or(|every| updated.elapsed() >= every);
        if visible && (!idle || due) {
            app.update(&mut device);
            updated = Instant::now();
        }
        if !app.keyboard() {
            keys = Keyboard::default();
        }
        // A key lighting up or going out is a change of picture too.
        redraw = touched || before != (app.clone(), look);
    }
}

/// Shows the application until the system ends it.
pub fn run(mut app: impl App) -> ! {
    let mut started = false;
    rd_ui::keep_running("APP", || -> Result<Infallible, Error> {
        let fonts = Fonts::load()?;
        if !started {
            app.start(&mut Device);
            started = true;
        }
        session(&mut app, &fonts)
    })
}
