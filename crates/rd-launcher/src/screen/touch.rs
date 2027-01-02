//! What a finger or a key does on the home screen.

use super::{HOLD, LONGEST_QUERY, Screen, set};
use rd_interfaces::device::sized;
use rd_interfaces::window::Event;
use rd_interfaces::{apps, config};
use rd_launcher::data::read;
use rd_launcher::layout;
use rd_launcher::menu::{Item, Menu, moved};
use rd_launcher::ribbon::{Search, listed};
use rd_service::{Error, connect};
use rd_ui::Rect;
use rd_ui::keyboard::{self, Typed};
use std::time::Instant;

impl Screen {
    /// Which application is at a place, and the area that lights up for it. Those of the drawer
    /// have none.
    pub(super) fn under(&self, x: i32, y: i32) -> Option<(Option<Rect>, usize)> {
        let apps = &self.art.home().apps;
        if self.motion.open() {
            let top = (layout::drawer_top() + layout::grid_top()) as i32;
            let keys = if self.search.typing {
                keyboard::height()
            } else {
                0
            };
            if y < top || y >= top + layout::grid_height(keys) as i32 {
                return None;
            }
            let down = y - top + self.motion.scroll as i32;
            return listed(apps, &self.search.query)
                .into_iter()
                .enumerate()
                .find(|&(at, _)| layout::tile(at, 0).contains(x, down))
                .map(|(_, app)| (None, app));
        }
        if self.motion.drawer > 0.0 {
            return None;
        }
        let app = layout::home_at(x, y, self.motion.page, apps.len())?;
        let area = if app < layout::DOCK {
            let icon = layout::dock(app);
            let by = sized(10);
            let (width, height) = (icon.width + 2 * by, icon.height + 2 * by);
            Rect::new(
                icon.x.saturating_sub(by),
                icon.y.saturating_sub(by),
                width,
                height,
            )
        } else {
            let start = layout::on_page(self.motion.page, apps.len()).start;
            layout::tile(app - start, layout::page_top(self.motion.page))
        };
        Some((Some(area), app))
    }

    pub(super) fn key(&mut self, typed: Typed) {
        match typed {
            Typed::Delete => {
                self.search.query.pop();
            }
            // Opens what was searched for: the first found.
            Typed::Enter => {
                let apps = &self.art.home().apps;
                let found = listed(apps, &self.search.query);
                if let Some(&first) = found.first()
                    && !self.search.query.is_empty()
                {
                    self.launch(first);
                }
                return;
            }
            Typed::Char(_) if self.search.query.chars().count() >= LONGEST_QUERY => return,
            Typed::Char(c) => self.search.query.push(c),
            // Seen to where the window is.
            Typed::Copy | Typed::Paste | Typed::Cut => return,
        }
        self.motion.scroll = 0.0;
        println!("[LAUNCHER] search: {}", self.search.query);
    }

    pub(super) fn tap(&mut self, x: i32, y: i32) {
        if self.motion.open() {
            // Positions from here are measured from the top of the drawer.
            let down = y - layout::drawer_top() as i32;
            if down < layout::field().y as i32 {
                self.motion.settle(false);
                return;
            }
            if layout::field().contains(x, down) {
                self.search.typing = true;
                println!("[LAUNCHER] typing");
                return;
            }
        }
        if let Some((_, app)) = self.under(x, y) {
            self.launch(app);
        }
    }

    pub(super) fn launch(&self, app: usize) {
        let id = self.art.home().apps[app].id.clone();
        println!("[LAUNCHER] opening {id}");
        // Failing to open one must not take the home screen down.
        let opened = connect(apps::NAME).and_then(|mut c| Ok(c.invoke::<apps::Open>(&id)?));
        if let Err(error) = opened {
            println!("[LAUNCHER] cannot open {id}: {error}");
        }
    }

    /// Puts the drawer away and forgets what was typed.
    pub(super) fn put_away(&mut self) {
        if self.motion.drawer > 0.0 {
            println!("[LAUNCHER] drawer closed");
        }
        self.motion.reset();
        self.search = Search::default();
        self.pressed = None;
        self.menu = None;
        self.held = None;
    }

    /// Whether a finger is resting on an application, so that time has to be watched.
    pub(super) fn holding(&self) -> bool {
        self.held.is_some() && self.pressed.is_some()
    }

    /// Opens the menu once a finger has rested long enough.
    pub(super) fn hold(&mut self) {
        if !self.holding() || self.held.is_none_or(|since| since.elapsed() < HOLD) {
            return;
        }
        self.held = None;
        if let Some((_, app)) = self.pressed.take() {
            let menu = Menu::new(&self.art.home().apps, app);
            println!("[LAUNCHER] menu for {}", menu.id);
            self.menu = Some(menu);
            self.lifting = true;
        }
    }

    pub(super) fn choose(&mut self, x: i32, y: i32) -> Result<(), Error> {
        let Some(menu) = &self.menu else {
            return Ok(());
        };
        let id = menu.id.clone();
        let done = match menu.choose(x, y) {
            Err(_) => Ok(()),
            Ok(None) => return Ok(()),
            // Only Settings may uninstall, so both go to the application's page there.
            Ok(Some(Item::Info | Item::Uninstall)) => {
                set(config::SETTINGS_ROUTE, format!("apps/{id}")).and_then(|()| {
                    let mut manager = connect(apps::NAME)?;
                    manager.invoke::<apps::Open>(&apps::SETTINGS.into())?;
                    Ok(())
                })
            }
            Ok(Some(Item::ToDock | Item::FromDock)) => {
                set(config::DOCK, moved(&self.art.home().apps, &id)).map(|()| {
                    println!("[LAUNCHER] dock changed");
                })
            }
        };
        // Failing must not take the home screen down.
        if let Err(error) = done {
            println!("[LAUNCHER] cannot do that: {error}");
        }
        self.menu = None;
        self.art.update(&self.fonts, read()?);
        Ok(())
    }

    pub(super) fn event(&mut self, event: Event) -> Result<(), Error> {
        match event {
            Event::Back { .. } => {
                if self.menu.take().is_some() {
                    self.lifting = false;
                } else if self.search.typing {
                    self.search.typing = false;
                } else if self.motion.drawer > 0.0 {
                    self.motion.settle(false);
                }
            }
            // The menu has every touch while it is open.
            Event::Button { x, y, pressed, .. } if self.menu.is_some() => {
                if !pressed {
                    if self.lifting {
                        self.lifting = false;
                        self.motion.release(x, y, self.now());
                    } else {
                        self.choose(x, y)?;
                    }
                }
            }
            Event::Motion { .. } if self.menu.is_some() => {}
            Event::Button { x, y, pressed, .. } if pressed => {
                let still = !self.motion.animating();
                self.motion.press(x, y, self.now());
                self.pressed = self.under(x, y).filter(|_| still);
                self.held = self.pressed.map(|_| Instant::now());
            }
            Event::Button { x, y, .. } => {
                let was_open = self.motion.open();
                let page = self.motion.page;
                if self.motion.release(x, y, self.now()) {
                    self.tap(x, y);
                }
                self.pressed = None;
                if was_open && self.motion.drawer < 1.0 {
                    println!("[LAUNCHER] drawer closing");
                }
                if page != self.motion.page {
                    println!("[LAUNCHER] page {}", self.motion.page);
                }
            }
            Event::Motion { x, y, .. } => {
                self.motion.motion(x, y, self.now());
                // Once it is a drag, nothing is being pressed.
                if self.under(x, y).map(|u| u.1) != self.pressed.map(|p| p.1) {
                    self.pressed = None;
                }
            }
            // The Home bar was pressed while already here.
            Event::Focus { focused: false, .. } => {
                if self.motion.drawer > 0.0 && !self.motion.touching() {
                    self.motion.settle(false);
                    self.search = Search::default();
                }
            }
            Event::Visible { visible, .. } => {
                self.visible = visible;
                if visible {
                    self.art.update(&self.fonts, read()?);
                    self.intro = Some(Instant::now());
                } else {
                    self.put_away();
                }
            }
            Event::Restyle { .. } => self.art.update(&self.fonts, read()?),
            Event::Typed { typed, .. } => self.key(typed),
            // The home screen is used with one finger.
            Event::Focus { .. }
            | Event::Key { .. }
            | Event::Finger { .. }
            | Event::Layout { .. }
            | Event::Volume { .. }
            | Event::Screenshot { .. }
            | Event::Media { .. } => {}
        }
        Ok(())
    }
}
