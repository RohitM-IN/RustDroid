//! The system's bars: status along the top, pulled down for a panel of quick settings, and the
//! Home bar along the bottom. The compositor keeps them above every application, so that there
//! is always a way home that nothing can cover or imitate.

#[cfg(target_os = "linux")]
mod view;

#[cfg(target_os = "linux")]
fn main() {
    rd_ui::keep_running("BAR", linux::session)
}

#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(target_os = "linux")]
mod linux {
    use crate::view::{self, Status};
    use rd_interfaces::window::{BAR_HEIGHT, Event, Placement, STATUS_HEIGHT};
    use rd_interfaces::{apps, lock, network, notifications, power};
    use rd_service::{Error, connect};
    use rd_ui::notices::Notices;
    use rd_ui::sheet::Sheet;
    use rd_ui::theme::{self, Theme};
    use rd_ui::{Canvas, Fonts, SCREEN, Window, time};
    use std::convert::Infallible;
    use std::time::{Duration, Instant};

    /// A finger that moves no further than this has tapped.
    const SLOP: i32 = 20;
    /// Between pictures while the panel moves.
    const FRAME: Duration = Duration::from_millis(16);
    /// How often the network is looked at.
    const LOOK: Duration = Duration::from_secs(3);

    fn address() -> Option<String> {
        let found = connect(network::NAME)
            .and_then(|mut n| Ok(n.invoke::<network::Interfaces>(&())?))
            .ok()?;
        found.into_iter().find_map(|i| i.address)
    }

    fn wifi() -> Option<String> {
        let found = connect(network::NAME)
            .and_then(|mut n| Ok(n.invoke::<network::Status>(&())?))
            .ok()?;
        found?.connected
    }

    fn battery() -> Option<power::Battery> {
        connect(power::NAME)
            .and_then(|mut p| Ok(p.invoke::<power::Status>(&())?))
            .ok()?
    }

    struct Bars {
        fonts: Fonts,
        theme: Theme,
        offset: i32,
        status: Status,
        looked: Instant,
        top: Window,
        bottom: Window,
        panel: Option<(Window, Sheet)>,
        /// Where the finger now down began.
        from: i32,
        pressed: bool,
        notices: Notices,
    }

    fn open(x: u32, y: u32, width: u32, height: u32) -> Result<Window, Error> {
        Window::open(Placement {
            x,
            y,
            width,
            height,
        })
    }

    impl Bars {
        fn new() -> Result<Self, Box<dyn std::error::Error>> {
            let offset = time::offset();
            let (now, date) = time::now(offset);
            Ok(Self {
                fonts: Fonts::load()?,
                theme: theme::current()?,
                offset,
                status: Status {
                    time: now,
                    date,
                    address: address(),
                    wifi: wifi(),
                    battery: battery(),
                    notified: false,
                },
                looked: Instant::now(),
                top: open(0, 0, SCREEN.0, STATUS_HEIGHT)?,
                bottom: open(0, SCREEN.1 - BAR_HEIGHT, SCREEN.0, BAR_HEIGHT)?,
                panel: None,
                from: 0,
                pressed: false,
                notices: Notices::default(),
            })
        }

        /// Only what differs from what is shown is sent.
        fn draw(&mut self) -> Result<(), Error> {
            let mut canvas = Canvas::new(SCREEN.0, STATUS_HEIGHT);
            view::status(&mut canvas, &self.fonts, &self.theme, &self.status);
            self.top.show(&canvas)?;
            let mut canvas = Canvas::new(SCREEN.0, BAR_HEIGHT);
            view::home_bar(&mut canvas, &self.theme, self.pressed);
            self.bottom.show(&canvas)?;
            if let Some((panel, _)) = &mut self.panel {
                let mut canvas = Canvas::new(view::PANEL.0, view::PANEL.1);
                let list = &self.notices.list;
                view::panel(&mut canvas, &self.fonts, &self.theme, &self.status, list);
                panel.show(&canvas)?;
            }
            Ok(())
        }

        /// Makes the panel, out of sight above the screen, for a finger to pull down.
        fn raise_panel(&mut self) -> Result<(), Error> {
            let mut window = open(0, 0, view::PANEL.0, view::PANEL.1)?;
            window.shift(-(view::PANEL.1 as i32))?;
            self.panel = Some((window, Sheet::new(view::PANEL.1 as f32)));
            self.draw()
        }

        fn close_panel(&mut self) {
            if let Some((_, sheet)) = &mut self.panel {
                sheet.settle(false);
            }
        }

        /// Moves the panel to where it now is, and takes it away once it is out of sight.
        fn slide(&mut self) -> Result<(), Error> {
            let Some((window, sheet)) = &mut self.panel else {
                return Ok(());
            };
            if let Some(down) = sheet.step() {
                window.shift(down - view::PANEL.1 as i32)?;
                if sheet.arrived() {
                    let state = if down == 0 { "closed" } else { "opened" };
                    println!("[BAR] panel {state}");
                }
            }
            if sheet.gone()
                && let Some((window, _)) = self.panel.take()
            {
                window.close()?;
            }
            Ok(())
        }

        /// A tap on the panel.
        fn choose(&mut self, x: i32, y: i32) -> Result<(), Box<dyn std::error::Error>> {
            if view::DARK.contains(x, y) {
                theme::choose(self.theme.with_light(!self.theme.is_light()))?;
            } else if view::LOCK.contains(x, y) {
                connect(lock::NAME)?.invoke::<lock::Lock>(&())?;
                self.close_panel();
            } else if view::SETTINGS.contains(x, y) || view::NETWORK.contains(x, y) {
                self.close_panel();
                connect(apps::NAME)?.invoke::<apps::Open>(&apps::SETTINGS.into())?;
            } else {
                self.choose_notice(x, y)?;
            }
            Ok(())
        }

        /// A tap on a notification opens its application, or on its cross only takes it away.
        fn choose_notice(&mut self, x: i32, y: i32) -> Result<(), Box<dyn std::error::Error>> {
            let shown = self.notices.list.iter().take(view::CARDS);
            let found = shown
                .enumerate()
                .find(|(at, _)| view::card(*at).contains(x, y));
            let Some((at, notice)) = found else {
                return Ok(());
            };
            let (uid, id, app) = (notice.uid, notice.id, notice.app.clone());
            let area = view::card(at);
            if x < (area.x + area.width - view::CROSS) as i32 {
                self.close_panel();
                connect(apps::NAME)?.invoke::<apps::Open>(&app)?;
            }
            connect(notifications::NAME)?.invoke::<notifications::Dismiss>(&(uid, id))?;
            Ok(())
        }

        fn handle(&mut self, event: Event) -> Result<(), Box<dyn std::error::Error>> {
            match event {
                Event::Restyle { .. } => {
                    self.theme = theme::current()?;
                    self.offset = time::offset();
                }
                Event::Button {
                    surface,
                    x,
                    y,
                    pressed,
                } => {
                    if pressed {
                        self.from = y;
                    }
                    if surface == self.bottom.id() {
                        self.pressed = pressed;
                        if !pressed {
                            self.close_panel();
                            connect(apps::NAME)?.invoke::<apps::Home>(&())?;
                        }
                    } else if surface == self.top.id() {
                        if pressed && self.panel.is_none() {
                            self.raise_panel()?;
                        }
                        if let Some((_, sheet)) = &mut self.panel {
                            if pressed {
                                sheet.hold(y);
                            } else {
                                sheet.release();
                            }
                        }
                    } else if let Some((window, sheet)) = &mut self.panel
                        && window.id() == surface
                    {
                        if pressed {
                            sheet.hold(y);
                        } else {
                            sheet.release();
                            if (y - self.from).abs() <= SLOP {
                                self.choose(x, y)?;
                            }
                        }
                    }
                }
                Event::Motion { y, .. } => {
                    if let Some((_, sheet)) = &mut self.panel {
                        sheet.drag(y);
                    }
                }
                _ => {}
            }
            Ok(())
        }

        fn run(mut self) -> Result<Infallible, Box<dyn std::error::Error>> {
            self.draw()?;
            println!("[BAR] shown");
            loop {
                // Events of all the windows arrive together. Waits, up to a second, only
                // while nothing is moving.
                let moving = self.panel.as_ref().is_some_and(|(_, sheet)| sheet.moving());
                let events = if moving {
                    std::thread::sleep(FRAME);
                    self.bottom.poll_events()?
                } else {
                    self.bottom.next_events()?
                };
                for event in events {
                    self.handle(event)?;
                }
                self.slide()?;
                (self.status.time, self.status.date) = time::now(self.offset);
                self.notices.refresh();
                self.status.notified = !self.notices.list.is_empty();
                if self.looked.elapsed() >= LOOK {
                    self.status.address = address();
                    self.status.wifi = wifi();
                    self.status.battery = battery();
                    self.looked = Instant::now();
                }
                self.draw()?;
            }
        }
    }

    pub fn session() -> Result<Infallible, Box<dyn std::error::Error>> {
        Bars::new()?.run()
    }
}
