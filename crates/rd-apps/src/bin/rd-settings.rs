//! Settings. Part of the system: its window always exists, and is on screen while the
//! application manager has it in the foreground.

#[cfg(target_os = "linux")]
fn main() {
    loop {
        // Fails while the compositor or a service is away; a new session creates a new window.
        let Err(error) = linux::session();
        println!("[SETTINGS] waiting: {error}");
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}

#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(target_os = "linux")]
mod linux {
    use rd_apps::SCREEN;
    use rd_apps::settings::scroll::Fling;
    use rd_apps::settings::view::{
        BACK, Block, Drawn, Frame, HEIGHT, Key, Placed, block_at, key_at, layout,
    };
    use rd_apps::settings::{Action, Data, Page, Source, search};
    use rd_common::{OS_NAME, OS_VERSION};
    use rd_interfaces::permissions::{List, Set};
    use rd_interfaces::window::{Event, Placement};
    use rd_interfaces::{apps, config, network, packages, permissions, storage};
    use rd_service::{Error, connect};
    use rd_ui::theme::Theme;
    use rd_ui::{Canvas, Fonts, Window};
    use std::convert::Infallible;
    use std::time::{Duration, Instant};

    /// A press that moves further than this scrolls instead of choosing.
    const SLOP: i32 = 12;
    /// Between pictures while the list is moving by itself.
    const FRAME: Duration = Duration::from_millis(16);
    /// A finger that rested this long before lifting does not fling.
    const RESTED: Duration = Duration::from_millis(80);
    const LONGEST_QUERY: usize = 24;

    fn get(key: &str) -> Result<Option<String>, Error> {
        Ok(connect(config::NAME)?.invoke::<config::Get>(&key.into())?)
    }

    fn read(data: &mut Data, sources: &[Source]) -> Result<(), Error> {
        data.os = (OS_NAME.into(), OS_VERSION.into());
        data.dark = get(config::THEME)?.as_deref() != Some("light");
        for source in sources {
            match source {
                Source::Network => {
                    let mut found = connect(network::NAME)?.invoke::<network::Interfaces>(&())?;
                    found.retain(|i| i.name != "lo");
                    data.interfaces = found;
                }
                Source::Storage => {
                    data.volumes = connect(storage::NAME)?.invoke::<storage::Volumes>(&())?;
                }
                Source::Apps => {
                    data.apps = connect(packages::NAME)?.invoke::<packages::List>(&())?;
                }
                Source::Permissions => {
                    data.permissions = connect(permissions::NAME)?.invoke::<List>(&())?;
                }
                Source::Boot => data.boot = get("boot.count")?.unwrap_or_else(|| "-".into()),
            }
        }
        Ok(())
    }

    /// The letter a key of a hardware keyboard types, by its Linux key code.
    fn typed(code: u16) -> Option<Key> {
        let rows = [(16, "qwertyuiop"), (30, "asdfghjkl"), (44, "zxcvbnm")];
        match code {
            14 => Some(Key::Delete),
            57 => Some(Key::Space),
            _ => rows.iter().find_map(|(first, letters)| {
                let at = usize::from(code.checked_sub(*first)?);
                letters.chars().nth(at).map(Key::Letter)
            }),
        }
    }

    /// A finger on the screen.
    struct Press {
        x: i32,
        from: i32,
        /// How far the list was scrolled when it landed.
        start: u32,
        moved: bool,
        /// Where and when it was last seen, and how fast the list is going with it.
        last: (i32, Instant),
        speed: f32,
    }

    /// The window and the page on it.
    struct Screen {
        fonts: Fonts,
        window: Window,
        canvas: Canvas,
        drawn: Drawn,
        data: Data,
        /// The pages gone through to get here, each with how far it was scrolled.
        path: Vec<(Page, u32)>,
        placed: Vec<Placed>,
        title: String,
        query: String,
        scroll: u32,
        pressed: Option<usize>,
    }

    impl Screen {
        fn page(&self) -> Page {
            self.path
                .last()
                .map_or(Page::Main, |(page, _)| page.clone())
        }

        fn frame(&self) -> Frame<'_> {
            let page = self.page();
            Frame {
                placed: &self.placed,
                scroll: self.scroll,
                pressed: self.pressed,
                title: &self.title,
                back: page != Page::Main,
                query: (page == Page::Search).then_some(self.query.as_str()),
            }
        }

        /// Lays the page out again, after it or what it shows has changed.
        fn arrange(&mut self) -> Result<(), Error> {
            let page = self.page();
            self.title = page.title(&self.data);
            self.placed = if page == Page::Search {
                layout(None, false, search(&self.query, &self.data))
            } else {
                let title = Some(self.title.as_str());
                layout(title, page == Page::Main, page.sections(&self.data))
            };
            self.scroll = self.scroll.min(self.frame().most());
            self.pressed = None;
            self.show()
        }

        /// Draws what has changed: rows drawn before are only copied.
        fn show(&mut self) -> Result<(), Error> {
            let theme = Theme::named(Some(if self.data.dark { "dark" } else { "light" }));
            let page = self.page();
            let frame = Frame {
                placed: &self.placed,
                scroll: self.scroll,
                pressed: self.pressed,
                title: &self.title,
                back: page != Page::Main,
                query: (page == Page::Search).then_some(self.query.as_str()),
            };
            frame.draw(&mut self.canvas, &self.fonts, theme, &mut self.drawn);
            self.window.show(&self.canvas)
        }

        fn scroll_to(&mut self, to: u32) -> Result<(), Error> {
            if to != self.scroll {
                self.scroll = to;
                self.show()?;
            }
            Ok(())
        }

        fn go(&mut self, page: Page) -> Result<(), Error> {
            read(&mut self.data, page.needs())?;
            println!("[SETTINGS] page: {}", page.title(&self.data));
            if let Some((_, scroll)) = self.path.last_mut() {
                *scroll = self.scroll;
            } else {
                self.path.push((Page::Main, self.scroll));
            }
            if page == Page::Search {
                self.query.clear();
            }
            self.path.push((page, 0));
            self.scroll = 0;
            self.arrange()
        }

        fn back(&mut self) -> Result<(), Error> {
            self.path.pop();
            self.scroll = self.path.last().map_or(0, |(_, scroll)| *scroll);
            let page = self.page();
            read(&mut self.data, page.needs())?;
            println!("[SETTINGS] page: {}", page.title(&self.data));
            self.arrange()
        }

        /// Returns to the main page, which is what opening shows.
        fn reset(&mut self) -> Result<(), Error> {
            self.path.clear();
            self.query.clear();
            self.scroll = 0;
            read(&mut self.data, Page::Main.needs())?;
            self.arrange()
        }

        fn key(&mut self, key: Key) -> Result<(), Error> {
            match key {
                Key::Delete => {
                    self.query.pop();
                }
                _ if self.query.len() >= LONGEST_QUERY => return Ok(()),
                Key::Letter(letter) => self.query.push(letter),
                Key::Space => self.query.push(' '),
            }
            self.scroll = 0;
            self.arrange()?;
            let results = self.placed.len();
            println!("[SETTINGS] search: {} ({results})", self.query);
            Ok(())
        }

        fn act(&mut self, action: Action) -> Result<(), Error> {
            match action {
                Action::Open(page) => return self.go(page),
                Action::Set(uid, permission, choice) => {
                    println!("[SETTINGS] {permission} = {choice:?}");
                    let args = (uid, permission, choice.into());
                    connect(permissions::NAME)?.invoke::<Set>(&args)?;
                }
                Action::ForceStop(id) => {
                    connect(apps::NAME)?.invoke::<apps::Stop>(&id)?;
                    println!("[SETTINGS] stopped {id}");
                }
                Action::Uninstall(id) => {
                    connect(packages::NAME)?.invoke::<packages::Remove>(&id)?;
                    println!("[SETTINGS] uninstalled {id}");
                    return self.back();
                }
                Action::ToggleTheme => {
                    let value = if self.data.dark { "light" } else { "dark" };
                    connect(config::NAME)?
                        .invoke::<config::Set>(&(config::THEME.into(), value.into()))?;
                    println!("[SETTINGS] theme = {value}");
                }
            }
            let needs = self.page().needs();
            read(&mut self.data, needs)?;
            self.arrange()
        }

        fn tap(&mut self, x: i32, y: i32) -> Result<(), Error> {
            let page = self.page();
            if page != Page::Main && BACK.contains(x, y) {
                return self.back();
            }
            if page == Page::Search
                && let Some(key) = key_at(x, y)
            {
                return self.key(key);
            }
            let bottom = self.frame().bottom();
            let found = block_at(&self.placed, x, y, self.scroll, bottom);
            match found.map(|i| self.placed[i].block.clone()) {
                Some(Block::SearchBar) => self.go(Page::Search),
                Some(Block::Row { row, .. }) => match row.action {
                    Some(action) => self.act(action),
                    None => Ok(()),
                },
                _ => Ok(()),
            }
        }

        /// What lights up under a finger.
        fn touched(&self, x: i32, y: i32) -> Option<usize> {
            let bottom = self.frame().bottom();
            block_at(&self.placed, x, y, self.scroll, bottom).filter(|&i| {
                match &self.placed[i].block {
                    Block::SearchBar => true,
                    Block::Row { row, .. } => row.action.is_some(),
                    _ => false,
                }
            })
        }
    }

    pub fn session() -> Result<Infallible, Box<dyn std::error::Error>> {
        let mut screen = Screen {
            fonts: Fonts::load()?,
            window: Window::open(Placement {
                x: 0,
                y: 0,
                width: SCREEN.0,
                height: HEIGHT,
            })?,
            canvas: Canvas::new(SCREEN.0, HEIGHT),
            drawn: Drawn::default(),
            data: Data::default(),
            path: Vec::new(),
            placed: Vec::new(),
            title: String::new(),
            query: String::new(),
            scroll: 0,
            pressed: None,
        };
        // Drawn before it is first opened, so that opening shows it at once.
        screen.reset()?;

        let mut press: Option<Press> = None;
        // The list moving by itself, and when it was last moved on.
        let mut fling: Option<(Fling, Instant)> = None;
        loop {
            let events = if let Some((moving, at)) = &mut fling {
                std::thread::sleep(FRAME);
                let now = Instant::now();
                let (to, goes_on) = moving.step((now - *at).as_secs_f32(), screen.frame().most());
                *at = now;
                screen.scroll_to(to)?;
                if !goes_on {
                    fling = None;
                    println!("[SETTINGS] at rest: {to}");
                }
                screen.window.poll_events()?
            } else {
                screen.window.next_events()?
            };
            for event in events {
                match event {
                    Event::Visible { visible: true, .. } => {
                        // The figures may have changed since it was last seen.
                        let needs = screen.page().needs();
                        read(&mut screen.data, needs)?;
                        screen.arrange()?;
                        println!("[SETTINGS] opened");
                    }
                    Event::Visible { visible: false, .. } => {
                        (press, fling) = (None, None);
                        screen.reset()?;
                        println!("[SETTINGS] closed");
                    }
                    Event::Button {
                        x,
                        y,
                        pressed: true,
                        ..
                    } => {
                        // Touching a moving list stops it, and chooses nothing.
                        let stopped = fling.take().is_some();
                        press = Some(Press {
                            x,
                            from: y,
                            start: screen.scroll,
                            moved: stopped,
                            last: (y, Instant::now()),
                            speed: 0.0,
                        });
                        if !stopped {
                            screen.pressed = screen.touched(x, y);
                            screen.show()?;
                        }
                    }
                    Event::Motion { x, y, .. } => {
                        let Some(press) = &mut press else {
                            continue;
                        };
                        press.moved |=
                            (y - press.from).abs() > SLOP || (x - press.x).abs() > SLOP * 4;
                        if !press.moved {
                            continue;
                        }
                        screen.pressed = None;
                        let now = Instant::now();
                        let seconds = (now - press.last.1).as_secs_f32().max(0.001);
                        let speed = (press.last.0 - y) as f32 / seconds;
                        press.speed = press.speed * 0.4 + speed * 0.6;
                        press.last = (y, now);
                        let most = screen.frame().most() as i32;
                        let to = (press.start as i32 + press.from - y).clamp(0, most) as u32;
                        screen.scroll_to(to)?;
                    }
                    Event::Button {
                        x,
                        y,
                        pressed: false,
                        ..
                    } => {
                        let Some(press) = press.take() else {
                            continue;
                        };
                        screen.pressed = None;
                        if !press.moved {
                            screen.tap(x, y)?;
                            screen.show()?;
                        } else if press.last.1.elapsed() < RESTED {
                            fling = Fling::start(screen.scroll, press.speed)
                                .map(|f| (f, Instant::now()));
                        }
                    }
                    Event::Key { code, value, .. } => {
                        if value != 0
                            && screen.page() == Page::Search
                            && let Some(key) = typed(code)
                        {
                            screen.key(key)?;
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}
