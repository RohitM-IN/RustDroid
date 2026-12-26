//! Settings. Part of the system: its window always exists, and is on screen while the
//! application manager has it in the foreground.

#[cfg(target_os = "linux")]
fn main() {
    loop {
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
    use rd_apps::settings::{
        Action, BACK, Control, Data, HEADER, Item, Page, VIEWPORT, height, row_at, rows,
    };
    use rd_common::{OS_NAME, OS_VERSION};
    use rd_interfaces::permissions::{List, Set};
    use rd_interfaces::window::{BAR_HEIGHT, Event, Placement};
    use rd_interfaces::{apps, config, network, packages, permissions, storage};
    use rd_service::{Error, connect};
    use rd_ui::theme::Theme;
    use rd_ui::{Canvas, Fonts, Rect, Window};
    use std::convert::Infallible;

    /// A press that moves further than this scrolls instead of choosing.
    const SLOP: i32 = 12;

    fn get(key: &str) -> Result<Option<String>, Error> {
        Ok(connect(config::NAME)?.invoke::<config::Get>(&key.into())?)
    }

    fn read() -> Result<Data, Error> {
        let mut interfaces = connect(network::NAME)?.invoke::<network::Interfaces>(&())?;
        interfaces.retain(|i| i.name != "lo");
        Ok(Data {
            os: (OS_NAME.into(), OS_VERSION.into()),
            boot: get("boot.count")?.unwrap_or_else(|| "-".into()),
            interfaces,
            volumes: connect(storage::NAME)?.invoke::<storage::Volumes>(&())?,
            apps: connect(packages::NAME)?.invoke::<packages::List>(&())?,
            permissions: connect(permissions::NAME)?.invoke::<List>(&())?,
            dark: get(config::THEME)?.as_deref() != Some("light"),
        })
    }

    fn theme(data: &Data) -> Theme {
        Theme::named(Some(if data.dark { "dark" } else { "light" }))
    }

    fn row(canvas: &mut Canvas, fonts: &Fonts, theme: &Theme, area: Rect, item: &Item) {
        canvas.round(area, 28.0, theme.card, theme.card_alpha);
        let mut left = area.x + 28;
        if let Some(colour) = item.icon {
            let (x, y) = (area.x + 56, area.y + area.height / 2);
            canvas.circle(x, y, 32, colour);
            let initial: String = item.title.chars().take(1).collect();
            let start = x - fonts.semibold.width(&initial, 30.0) / 2;
            canvas.text(&fonts.semibold, &initial, start, y - 19, 30.0, 0xFF_FFFF);
            left += 84;
        }
        let top = if item.subtitle.is_empty() {
            area.y + 36
        } else {
            area.y + 18
        };
        canvas.text(&fonts.regular, &item.title, left, top, 32.0, theme.text);
        canvas.text(
            &fonts.regular,
            &item.subtitle,
            left,
            area.y + 64,
            24.0,
            theme.muted,
        );

        let right = area.x + area.width - 64;
        let middle = area.y + area.height / 2;
        match item.control {
            Control::None => {}
            Control::Radio(chosen) => {
                canvas.circle(
                    right,
                    middle,
                    22,
                    if chosen { theme.accent } else { theme.muted },
                );
                canvas.circle(right, middle, 17, theme.top);
                if chosen {
                    canvas.circle(right, middle, 11, theme.accent);
                }
            }
            Control::Switch(on) => {
                let track = Rect::new(right - 68, middle - 26, 96, 52);
                let colour = if on { theme.accent } else { theme.muted };
                canvas.round(track, 26.0, colour, 255);
                let knob = if on { track.x + 70 } else { track.x + 26 };
                canvas.circle(
                    knob,
                    middle,
                    19,
                    if on { theme.on_accent } else { theme.top },
                );
            }
        }
        if let Some((used, total)) = item.bar {
            let width = area.width - 56;
            let filled = u128::from(used) * u128::from(width) / u128::from(total.max(1));
            let filled = (filled as u32).clamp(12, width);
            let track = Rect::new(area.x + 28, area.y + 112, width, 12);
            canvas.round(track, 6.0, theme.muted, 60);
            canvas.round(
                Rect::new(track.x, track.y, filled, 12),
                6.0,
                theme.accent,
                255,
            );
        }
    }

    /// The window and the page on it.
    struct Screen {
        fonts: Fonts,
        window: Window,
        canvas: Canvas,
        /// All of the page's rows, of which the screen shows a part.
        content: Canvas,
        data: Data,
        /// The pages gone through to get here; the last one is showing.
        path: Vec<Page>,
        items: Vec<Item>,
        scroll: u32,
    }

    impl Screen {
        fn page(&self) -> Page {
            self.path.last().cloned().unwrap_or(Page::Main)
        }

        /// Draws the page afresh, after it or what it shows has changed.
        fn draw(&mut self) -> Result<(), Error> {
            let page = self.page();
            let theme = theme(&self.data);
            self.items = page.items(&self.data);
            let tall = height(&self.items).max(VIEWPORT);
            self.scroll = self.scroll.min(tall - VIEWPORT);

            self.content = Canvas::new(SCREEN.0, tall);
            self.content.gradient(theme.top, theme.top);
            for (area, item) in rows(&self.items) {
                row(&mut self.content, &self.fonts, &theme, area, item);
            }

            let canvas = &mut self.canvas;
            canvas.gradient(theme.top, theme.top);
            if page != Page::Main {
                canvas.round(BACK, 44.0, theme.card, theme.card_alpha);
                canvas.chevron_left(BACK, theme.text);
            }
            let title = page.title(&self.data);
            canvas.text(&self.fonts.semibold, &title, 40, 170, 52.0, theme.text);
            self.show()
        }

        /// Puts the scrolled part of the rows on screen.
        fn show(&mut self) -> Result<(), Error> {
            self.canvas
                .copy_rows(&self.content, self.scroll, HEADER, VIEWPORT);
            self.window.show(&self.canvas)
        }

        fn go(&mut self, page: Page) -> Result<(), Error> {
            println!("[SETTINGS] page: {}", page.title(&self.data));
            self.path.push(page);
            self.scroll = 0;
            self.draw()
        }

        fn back(&mut self) -> Result<(), Error> {
            self.path.pop();
            self.scroll = 0;
            println!("[SETTINGS] page: {}", self.page().title(&self.data));
            self.draw()
        }

        fn act(&mut self, action: Action) -> Result<(), Error> {
            match action {
                Action::Open(page) => return self.go(page),
                Action::Set(uid, permission, choice) => {
                    println!("[SETTINGS] {permission} = {choice:?}");
                    connect(permissions::NAME)?.invoke::<Set>(&(uid, permission, choice))?;
                }
                Action::ForceStop(id) => {
                    connect(apps::NAME)?.invoke::<apps::Stop>(&id)?;
                    println!("[SETTINGS] stopped {id}");
                }
                Action::Uninstall(id) => {
                    connect(packages::NAME)?.invoke::<packages::Remove>(&id)?;
                    println!("[SETTINGS] uninstalled {id}");
                    self.data = read()?;
                    return self.back();
                }
                Action::ToggleTheme => {
                    let value = if self.data.dark { "light" } else { "dark" };
                    connect(config::NAME)?
                        .invoke::<config::Set>(&(config::THEME.into(), value.into()))?;
                    println!("[SETTINGS] theme = {value}");
                }
            }
            self.data = read()?;
            self.draw()
        }
    }

    pub fn session() -> Result<Infallible, Box<dyn std::error::Error>> {
        let (width, tall) = (SCREEN.0, SCREEN.1 - BAR_HEIGHT);
        let mut screen = Screen {
            fonts: Fonts::load()?,
            window: Window::open(Placement {
                x: 0,
                y: 0,
                width,
                height: tall,
            })?,
            canvas: Canvas::new(width, tall),
            content: Canvas::new(width, VIEWPORT),
            data: read()?,
            path: Vec::new(),
            items: Vec::new(),
            scroll: 0,
        };
        // Drawn before it is first opened, so that opening shows it at once.
        screen.draw()?;

        // Where a press began, how far the page was scrolled then, and whether it has moved.
        let mut press: Option<(i32, i32, u32, bool)> = None;
        loop {
            for event in screen.window.next_events()? {
                match event {
                    Event::Visible { visible: true, .. } => {
                        // The figures may have changed since it was last seen.
                        screen.data = read()?;
                        screen.draw()?;
                        println!("[SETTINGS] opened");
                    }
                    Event::Visible { visible: false, .. } => {
                        press = None;
                        // The main page is what opening shows.
                        screen.path.clear();
                        screen.scroll = 0;
                        screen.draw()?;
                        println!("[SETTINGS] closed");
                    }
                    Event::Button {
                        x,
                        y,
                        pressed: true,
                        ..
                    } => press = Some((x, y, screen.scroll, false)),
                    Event::Motion { y, .. } => {
                        let Some((_, from, start, moved)) = &mut press else {
                            continue;
                        };
                        *moved |= (y - *from).abs() > SLOP;
                        let most = height(&screen.items).saturating_sub(VIEWPORT) as i32;
                        let to = (*start as i32 + *from - y).clamp(0, most) as u32;
                        if *moved && to != screen.scroll {
                            screen.scroll = to;
                            screen.show()?;
                        }
                    }
                    Event::Button {
                        x,
                        y,
                        pressed: false,
                        ..
                    } => {
                        let Some((_, _, _, false)) = press.take() else {
                            continue;
                        };
                        if screen.page() != Page::Main && BACK.contains(x, y) {
                            screen.back()?;
                        } else if let Some(action) = row_at(&screen.items, x, y, screen.scroll)
                            .and_then(|item| item.action.clone())
                        {
                            screen.act(action)?;
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}
