//! The home screen. The compositor keeps it beneath every other window.

// Only the unit tests use these outside Linux.
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

#[cfg(target_os = "linux")]
fn main() {
    rd_ui::keep_running("LAUNCHER", linux::session)
}

#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(target_os = "linux")]
mod linux {
    use rd_interfaces::window::{Event, Placement};
    use rd_interfaces::{apps, config};
    use rd_launcher::data::read;
    use rd_launcher::layout;
    use rd_launcher::menu::{Item, Menu, moved};
    use rd_launcher::motion::Motion;
    use rd_launcher::ribbon::{Art, Search, listed};
    use rd_service::{Error, connect};
    use rd_ui::keyboard::{self, Keyboard, Typed};
    use rd_ui::{Canvas, Fonts, Rect, SCREEN, Window};
    use std::convert::Infallible;
    use std::time::{Duration, Instant};

    /// The time between pictures of something moving.
    const FRAME: Duration = Duration::from_millis(16);
    /// How long the orbit takes to come to rest on returning home.
    const INTRO: f32 = 0.6;
    const LONGEST_QUERY: usize = 24;
    /// A finger resting this long on an application opens its menu.
    const HOLD: Duration = Duration::from_millis(500);

    fn set(key: &str, value: String) -> Result<(), Error> {
        connect(config::NAME)?.invoke::<config::Set>(&(key.into(), value))?;
        Ok(())
    }

    struct Screen {
        fonts: Fonts,
        art: Art,
        motion: Motion,
        search: Search,
        keyboard: Keyboard,
        menu: Option<Menu>,
        /// Since when a finger has rested on an application.
        held: Option<Instant>,
        /// The finger that opened the menu has not yet lifted.
        lifting: bool,
        /// Where a finger is holding an application down, and which.
        pressed: Option<(Rect, usize)>,
        /// Since when the orbit has been coming to rest.
        intro: Option<Instant>,
        /// No application covers it.
        visible: bool,
        clock: Instant,
    }

    impl Screen {
        fn now(&self) -> f32 {
            self.clock.elapsed().as_secs_f32()
        }

        /// Which application is at a place, and the area that lights up for it.
        fn under(&self, x: i32, y: i32) -> Option<(Rect, usize)> {
            let apps = &self.art.home().apps;
            if self.motion.open() {
                let top = (layout::DRAWER_TOP + layout::GRID_TOP) as i32;
                let keys = if self.search.typing {
                    keyboard::HEIGHT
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
                    .map(|(_, app)| (Rect::new(0, 0, 0, 0), app));
            }
            if self.motion.drawer > 0.0 {
                return None;
            }
            let app = layout::home_at(x, y, self.motion.page, apps.len())?;
            let area = if app < layout::DOCK {
                let icon = layout::dock(app);
                Rect::new(icon.x - 10, icon.y - 10, icon.width + 20, icon.height + 20)
            } else {
                let start = layout::on_page(self.motion.page, apps.len()).start;
                layout::tile(app - start, layout::page_top(self.motion.page))
            };
            Some((area, app))
        }

        fn key(&mut self, typed: Typed) {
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
            }
            self.motion.scroll = 0.0;
            println!("[LAUNCHER] search: {}", self.search.query);
        }

        /// Where the keyboard begins, when it is showing.
        fn keyboard_top() -> u32 {
            SCREEN.1 - rd_interfaces::window::BAR_HEIGHT - keyboard::HEIGHT
        }

        fn tap(&mut self, x: i32, y: i32) {
            if self.motion.open() {
                // Positions from here are measured from the top of the drawer.
                let down = y - layout::DRAWER_TOP as i32;
                if down < layout::FIELD.y as i32 {
                    self.motion.settle(false);
                    return;
                }
                if layout::FIELD.contains(x, down) {
                    self.search.typing = true;
                    println!("[LAUNCHER] typing");
                    return;
                }
            }
            if let Some((_, app)) = self.under(x, y) {
                self.launch(app);
            }
        }

        fn launch(&self, app: usize) {
            let id = self.art.home().apps[app].id.clone();
            println!("[LAUNCHER] opening {id}");
            // Failing to open one must not take the home screen down.
            let opened = connect(apps::NAME).and_then(|mut c| Ok(c.invoke::<apps::Open>(&id)?));
            if let Err(error) = opened {
                println!("[LAUNCHER] cannot open {id}: {error}");
            }
        }

        /// Puts the drawer away and forgets what was typed.
        fn put_away(&mut self) {
            if self.motion.drawer > 0.0 {
                println!("[LAUNCHER] drawer closed");
            }
            self.motion.reset();
            self.search = Search::default();
            self.keyboard = Keyboard::default();
            self.pressed = None;
            self.menu = None;
            self.held = None;
        }

        /// Whether a finger is resting on an application, so that time has to be watched.
        fn holding(&self) -> bool {
            self.held.is_some() && self.pressed.is_some()
        }

        /// Opens the menu once a finger has rested long enough.
        fn hold(&mut self) {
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

        fn choose(&mut self, x: i32, y: i32) -> Result<(), Error> {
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

        fn event(&mut self, event: Event) -> Result<(), Error> {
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
                // The keyboard has a finger on it from landing to lifting: none of it scrolls
                // or closes the drawer.
                Event::Button { x, y, pressed, .. }
                    if pressed
                        && self.search.typing
                        && self.motion.open()
                        && y >= Self::keyboard_top() as i32 =>
                {
                    let top = Self::keyboard_top();
                    if let Some(typed) = self.keyboard.press(top, x, y, Instant::now()) {
                        self.key(typed);
                    }
                }
                Event::Button { pressed, .. } if !pressed && self.keyboard.touched() => {
                    self.keyboard.release();
                }
                Event::Motion { .. } if self.keyboard.touched() => {}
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
                        self.keyboard = Keyboard::default();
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
                Event::Focus { .. } | Event::Key { .. } => {}
            }
            Ok(())
        }

        fn draw(&mut self, canvas: &mut Canvas) {
            let intro = self
                .intro
                .map_or(1.0, |since| since.elapsed().as_secs_f32() / INTRO);
            if intro >= 1.0 {
                self.intro = None;
            }
            let apps = &self.art.home().apps;
            self.motion.pages = layout::pages(apps.len());
            self.motion.page = self.motion.page.min(self.motion.pages - 1);
            let keys = if self.search.typing {
                keyboard::HEIGHT
            } else {
                0
            };
            let found = listed(apps, &self.search.query).len();
            self.motion.most = layout::most_scroll(found, layout::grid_height(keys)) as f32;
            self.search.look = self.keyboard.look();
            self.art.search(&self.fonts, &self.search);
            let pressed = self.pressed.map(|p| p.0).filter(|a| a.width > 0);
            self.art
                .compose(canvas, &self.motion, intro.min(1.0), pressed);
            let theme = self.art.home().theme;
            if self.search.typing {
                self.keyboard.draw_touched(canvas, &self.fonts, theme);
            }
            if let Some(menu) = &self.menu {
                menu.draw(canvas, &self.fonts, theme);
            }
        }
    }

    pub fn session() -> Result<Infallible, Error> {
        let fonts = Fonts::load()?;
        let (width, height) = SCREEN;
        let mut window = Window::open(Placement {
            x: 0,
            y: 0,
            width,
            height,
        })?;
        let mut canvas = Canvas::new(width, height);
        // The boot logo is up until the first picture, so that one should be complete. It needs
        // the applications; a summary that stays away is shown as unknown after a while.
        let started = Instant::now();
        let home = loop {
            let home = read()?;
            let summaries = home.online.is_some() && home.free_mib.is_some();
            if !home.apps.is_empty() && (summaries || started.elapsed() > Duration::from_secs(5)) {
                break home;
            }
            std::thread::sleep(Duration::from_millis(50));
        };
        let mut screen = Screen {
            art: Art::new(&fonts, home),
            fonts,
            motion: Motion::new(),
            search: Search::default(),
            keyboard: Keyboard::default(),
            menu: None,
            held: None,
            lifting: false,
            pressed: None,
            intro: None,
            visible: true,
            clock: Instant::now(),
        };
        screen.draw(&mut canvas);
        window.show(&canvas)?;
        println!("[LAUNCHER] shown");

        let mut frame = Instant::now();
        let mut was_open = false;
        loop {
            // A held key types as time goes by, so is waited on like something moving.
            let moving = screen.motion.animating()
                || screen.intro.is_some()
                || screen.keyboard.repeating()
                || screen.holding();
            let events = if moving {
                std::thread::sleep(FRAME.saturating_sub(frame.elapsed()));
                window.poll_events()?
            } else {
                window.next_events()?
            };
            let seconds = if moving {
                frame.elapsed().as_secs_f32()
            } else {
                0.0
            };
            frame = Instant::now();
            screen.motion.step(seconds);
            // Idle: pick up a new minute or a changed setting. Not while covered.
            let idle = events.is_empty() && !moving && screen.visible;
            if idle {
                let home = read()?;
                if home == *screen.art.home() {
                    continue;
                }
                screen.art.update(&screen.fonts, home);
            } else if events.is_empty() && !moving {
                continue;
            }
            for event in events {
                screen.event(event)?;
            }
            if let Some(typed) = screen.keyboard.repeat(Instant::now()) {
                screen.key(typed);
            }
            screen.hold();
            if screen.motion.drawer <= 0.0 && !screen.motion.touching() {
                screen.search = Search::default();
                screen.keyboard = Keyboard::default();
            }
            let open = screen.motion.open();
            if open && !was_open {
                println!("[LAUNCHER] drawer opened");
            }
            was_open = open;
            screen.draw(&mut canvas);
            window.show(&canvas)?;
        }
    }
}
