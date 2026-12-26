//! The home screen. The compositor keeps it beneath every other window.

// Only the unit tests use these outside Linux.
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

mod clock;
mod layout;
#[cfg(target_os = "linux")]
mod look;

#[cfg(target_os = "linux")]
fn main() {
    rd_ui::keep_running("LAUNCHER", linux::session)
}

#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(target_os = "linux")]
mod linux {
    use crate::clock::clock;
    use crate::layout as launcher;
    use crate::look::{Backdrop, card};
    use rd_interfaces::window::{Event, Placement};
    use rd_interfaces::{apps, network, storage};
    use rd_service::{Error, connect};
    use rd_ui::theme::{self, Theme};
    use rd_ui::{Canvas, Fonts, Rect, SCREEN, Window, centred};
    use std::convert::Infallible;
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    /// What the screen shows. It is redrawn only when this changes.
    #[derive(Clone, PartialEq)]
    struct Home {
        theme: Theme,
        time: String,
        date: String,
        online: Option<bool>,
        free_mib: Option<u64>,
        apps: Vec<apps::App>,
        pressed: Option<usize>,
    }

    impl Home {
        fn read(pressed: Option<usize>) -> Result<Self, Error> {
            let now = SystemTime::now().duration_since(UNIX_EPOCH);
            let (time, date) = clock(now.map_or(0, |elapsed| elapsed.as_secs()));
            // The summaries are optional: the home screen works without their services.
            let online = connect(network::NAME)
                .and_then(|mut c| Ok(c.invoke::<network::Interfaces>(&())?))
                .ok()
                .map(|found| found.iter().any(|i| i.up && i.name != "lo"));
            let free_mib = connect(storage::NAME)
                .and_then(|mut c| Ok(c.invoke::<storage::Volumes>(&())?))
                .ok()
                .and_then(|volumes| volumes.into_iter().find(|v| v.mount_point == "/data"))
                .map(|v| v.available_bytes >> 20);
            // Empty while the application manager is starting; read again when idle.
            let mut apps = connect(apps::NAME)
                .and_then(|mut c| Ok(c.invoke::<apps::List>(&())?))
                .unwrap_or_default();
            apps.truncate(launcher::MOST);
            Ok(Self {
                apps,
                theme: theme::current()?,
                time,
                date,
                online,
                free_mib,
                pressed,
            })
        }
    }

    fn summary(
        canvas: &mut Canvas,
        fonts: &Fonts,
        theme: &Theme,
        x: u32,
        title: &str,
        value: &str,
    ) {
        let area = Rect::new(x, 500, 312, 164);
        card(canvas, theme, area);
        canvas.circle(x + 42, area.y + 48, 8, theme.accent);
        canvas.text(
            &fonts.regular,
            title,
            x + 62,
            area.y + 32,
            26.0,
            theme.muted,
        );
        canvas.text(
            &fonts.semibold,
            value,
            x + 34,
            area.y + 88,
            38.0,
            theme.text,
        );
    }

    fn icon(canvas: &mut Canvas, fonts: &Fonts, app: &apps::App, area: Rect) {
        const WHITE: u32 = 0xFF_FFFF;
        const COLOURS: [u32; 4] = [0xD9_5B35, 0x2F_9E6B, 0x2F_7DD1, 0xC2_417A];
        let settings = app.id == apps::SETTINGS;
        let colour = if settings {
            0x6D_5BD0
        } else {
            let sum: usize = app.id.bytes().map(usize::from).sum();
            COLOURS[sum % COLOURS.len()]
        };
        canvas.shadow(area, 38.0, 20, 70);
        canvas.round(area, 38.0, colour, 255);
        let (x, y) = (area.x + area.width / 2, area.y + area.height / 2);
        if settings {
            // Three sliders.
            for (row, knob) in [(y - 26, x + 14), (y, x - 18), (y + 26, x + 4)] {
                canvas.round(Rect::new(x - 34, row - 4, 68, 8), 4.0, WHITE, 150);
                canvas.circle(knob, row, 11, WHITE);
            }
        } else {
            let initial: String = app
                .name
                .chars()
                .take(1)
                .flat_map(char::to_uppercase)
                .collect();
            centred(canvas, &fonts.semibold, &initial, x, y - 36, 60.0, WHITE);
        }
    }

    fn draw(canvas: &mut Canvas, backdrop: &mut Backdrop, fonts: &Fonts, home: &Home) {
        let theme = &home.theme;
        let middle = SCREEN.0 / 2;
        backdrop.paint(canvas, theme);
        centred(
            canvas,
            &fonts.semibold,
            &home.time,
            middle,
            150,
            180.0,
            theme.text,
        );
        centred(
            canvas,
            &fonts.regular,
            &home.date,
            middle,
            372,
            34.0,
            theme.muted,
        );

        let network = match home.online {
            Some(true) => "Connected",
            Some(false) => "Offline",
            None => "Unknown",
        };
        summary(canvas, fonts, theme, 36, "Network", network);
        let free = home
            .free_mib
            .map_or("Unknown".into(), |m| format!("{m} MB"));
        summary(canvas, fonts, theme, 372, "Free space", &free);

        card(canvas, theme, launcher::panel(home.apps.len()));
        for (index, app) in home.apps.iter().enumerate() {
            let area = launcher::tile(index);
            let mut at = launcher::icon(area);
            if home.pressed == Some(index) {
                at = Rect::new(at.x + 6, at.y + 6, at.width - 12, at.height - 12);
            }
            icon(canvas, fonts, app, at);
            let x = area.x + area.width / 2;
            let name: String = app.name.chars().take(11).collect();
            centred(
                canvas,
                &fonts.regular,
                &name,
                x,
                area.y + 138,
                26.0,
                theme.text,
            );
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
        let mut backdrop = Backdrop::default();
        // The boot logo is up until the first picture, so that one should be complete. It needs
        // the applications; a summary that stays away is shown as unknown after a while.
        let started = Instant::now();
        let mut home = loop {
            let home = Home::read(None)?;
            let summaries = home.online.is_some() && home.free_mib.is_some();
            if !home.apps.is_empty() && (summaries || started.elapsed() > Duration::from_secs(5)) {
                break home;
            }
            std::thread::sleep(Duration::from_millis(50));
        };
        draw(&mut canvas, &mut backdrop, &fonts, &home);
        window.show(&canvas)?;
        println!("[LAUNCHER] shown");

        loop {
            let events = window.next_events()?;
            let mut next = home.clone();
            // Idle: pick up a new minute or a changed setting.
            if events.is_empty() {
                next = Home::read(home.pressed)?;
            }
            for event in events {
                let Event::Button { x, y, pressed, .. } = event else {
                    continue;
                };
                let under = launcher::tile_at(x, y, next.apps.len());
                if !pressed
                    && under == next.pressed
                    && let Some(app) = under.map(|i| &next.apps[i])
                {
                    println!("[LAUNCHER] opening {}", app.id);
                    // Failing to open one must not take the home screen down.
                    let opened =
                        connect(apps::NAME).and_then(|mut c| Ok(c.invoke::<apps::Open>(&app.id)?));
                    if let Err(error) = opened {
                        println!("[LAUNCHER] cannot open {}: {error}", app.id);
                    }
                }
                next.pressed = under.filter(|_| pressed);
            }
            if next != home {
                home = next;
                draw(&mut canvas, &mut backdrop, &fonts, &home);
                window.show(&canvas)?;
            }
        }
    }
}
