//! The home screen. The compositor keeps it beneath every other window.

#[cfg(target_os = "linux")]
fn main() {
    loop {
        let Err(error) = linux::session();
        println!("[LAUNCHER] waiting: {error}");
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}

#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(target_os = "linux")]
mod linux {
    use rd_apps::{Backdrop, SCREEN, card, centred, clock, launcher};
    use rd_interfaces::window::{Event, Placement};
    use rd_interfaces::{config, network, storage};
    use rd_service::{Error, connect};
    use rd_ui::theme::Theme;
    use rd_ui::{Canvas, Fonts, Ink, Rect, Window, request_open};
    use std::convert::Infallible;
    use std::time::{SystemTime, UNIX_EPOCH};

    /// What the screen shows. It is redrawn only when this changes.
    #[derive(Clone, PartialEq)]
    struct Home {
        theme: Theme,
        time: String,
        date: String,
        online: Option<bool>,
        free_mib: Option<u64>,
        pressed: Option<&'static str>,
    }

    impl Home {
        fn read(pressed: Option<&'static str>) -> Result<Self, Error> {
            let setting = connect(config::NAME)?.invoke::<config::Get>(&"ui.theme".into())?;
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
            Ok(Self {
                theme: Theme::named(setting.as_deref()),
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

    fn icon(canvas: &mut Canvas, name: &str, area: Rect) {
        const WHITE: u32 = 0xFF_FFFF;
        let colour = if name == "settings" {
            0x6D_5BD0
        } else {
            0xD9_5B35
        };
        canvas.shadow(area, 38.0, 20, 70);
        canvas.round(area, 38.0, colour, 255);
        let (x, y) = (area.x + area.width / 2, area.y + area.height / 2);
        if name == "settings" {
            // Three sliders.
            for (row, knob) in [(y - 26, x + 14), (y, x - 18), (y + 26, x + 4)] {
                canvas.round(Rect::new(x - 34, row - 4, 68, 8), 4.0, WHITE, 150);
                canvas.circle(knob, row, 11, WHITE);
            }
        } else {
            // A brush stroke.
            let mut ink = Ink::new(SCREEN.0, SCREEN.1);
            let (x, y) = (x as i32, y as i32);
            let path = [(-30, 18), (-10, -12), (8, 8), (30, -18)];
            for (from, to) in path.iter().zip(&path[1..]) {
                let at = |p: &(i32, i32)| (x + p.0, y + p.1);
                canvas.line(&mut ink, at(from), at(to), 7, WHITE);
            }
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

        card(canvas, theme, Rect::new(24, 1148, 672, 244));
        for (name, label, area) in launcher::TILES {
            let mut at = launcher::icon(area);
            if home.pressed == Some(name) {
                at = Rect::new(at.x + 6, at.y + 6, at.width - 12, at.height - 12);
            }
            icon(canvas, name, at);
            let x = area.x + area.width / 2;
            centred(
                canvas,
                &fonts.regular,
                label,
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
        let mut home = Home::read(None)?;
        draw(&mut canvas, &mut backdrop, &fonts, &home);
        window.show(&canvas)?;
        println!("[LAUNCHER] shown");

        loop {
            let next = match window.next_event()? {
                Some(Event::Button { x, y, pressed, .. }) => {
                    let under = launcher::tile_at(x, y);
                    if !pressed
                        && under == home.pressed
                        && let Some(name) = under
                    {
                        println!("[LAUNCHER] opening {name}");
                        request_open(name)?;
                    }
                    Home {
                        pressed: under.filter(|_| pressed),
                        ..home.clone()
                    }
                }
                Some(_) => continue,
                // Idle: pick up a new minute or a changed setting.
                None => Home::read(home.pressed)?,
            };
            if next != home {
                home = next;
                draw(&mut canvas, &mut backdrop, &fonts, &home);
                window.show(&canvas)?;
            }
        }
    }
}
