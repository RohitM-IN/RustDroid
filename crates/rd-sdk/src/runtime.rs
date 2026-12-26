//! What `run` does: the window, events and redrawing.

use crate::{Access, App, HEIGHT, Permission, Screen, WIDTH};
use rd_interfaces::permissions::{NETWORK_STATE, Request, STORAGE_INFO, State, Status};
use rd_interfaces::window::{Event, Placement};
use rd_interfaces::{network, permissions, storage};
use rd_service::{Error, connect};
use rd_ui::theme::{self, Theme};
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
                        look = chosen_theme();
                    }
                }
                Event::Restyle { .. } => look = chosen_theme(),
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
    rd_ui::keep_running("APP", || -> Result<Infallible, Error> {
        let fonts = Fonts::load()?;
        session(&mut app, &fonts)
    })
}
