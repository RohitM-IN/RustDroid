//! What `run` does: the window, events and redrawing.

use crate::{Access, App, HEIGHT, Permission, Screen, WIDTH};
use rd_interfaces::permissions::{NETWORK_STATE, Request, STORAGE_INFO, State, Status};
use rd_interfaces::window::{Event, Placement};
use rd_interfaces::{config, network, permissions, storage};
use rd_service::{Error, connect};
use rd_ui::theme::Theme;
use rd_ui::{Canvas, Fonts, Window};
use std::convert::Infallible;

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

    /// Bytes free for data. `None` without [`Permission::StorageInfo`].
    pub fn free_storage(&mut self) -> Option<u64> {
        let found = connect(storage::NAME)
            .and_then(|mut c| Ok(c.invoke::<storage::Volumes>(&())?))
            .ok()?;
        let data = found.into_iter().find(|v| v.mount_point == "/data")?;
        Some(data.available_bytes)
    }

    /// Whether a network is up. `None` without [`Permission::NetworkState`].
    pub fn online(&mut self) -> Option<bool> {
        let found = connect(network::NAME)
            .and_then(|mut c| Ok(c.invoke::<network::Interfaces>(&())?))
            .ok()?;
        Some(found.iter().any(|i| i.up && i.name != "lo"))
    }
}

fn theme() -> Theme {
    let setting =
        connect(config::NAME).and_then(|mut c| Ok(c.invoke::<config::Get>(&config::THEME.into())?));
    Theme::named(setting.ok().flatten().as_deref())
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
    let mut look = theme();
    let mut visible = true;
    let mut redraw = true;
    loop {
        if redraw {
            canvas.gradient(look.top, look.bottom);
            app.draw(&mut Screen {
                canvas: &mut canvas,
                fonts,
                theme: look,
            });
            window.show(&canvas)?;
        }
        let before = (app.clone(), look);
        for event in window.next_events()? {
            match event {
                Event::Visible { visible: now, .. } => {
                    visible = now;
                    // It may have been changed while away.
                    if now {
                        look = theme();
                    }
                }
                Event::Button {
                    x,
                    y,
                    pressed: false,
                    ..
                } => app.tap(x, y, &mut device),
                _ => {}
            }
        }
        if visible {
            app.update(&mut device);
        }
        redraw = before != (app.clone(), look);
    }
}

/// Shows the application until the system ends it.
pub fn run(mut app: impl App) -> ! {
    loop {
        // Fails while the compositor is away; a new session creates a new window.
        let failed = match Fonts::load() {
            Ok(fonts) => {
                let Err(error) = session(&mut app, &fonts);
                error.to_string()
            }
            Err(error) => error.to_string(),
        };
        println!("[APP] waiting: {failed}");
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}
