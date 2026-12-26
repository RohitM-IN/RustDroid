//! System information and settings, shown when the launcher asks.

#[cfg(target_os = "linux")]
fn main() {
    let mut requests = rd_ui::watch_open("settings");
    // Loaded once: opening must not wait for it.
    let mut screen = None;
    loop {
        rd_ui::wait_open(&mut requests);
        if let Err(error) = linux::session(&mut screen) {
            println!("[SETTINGS] failed: {error}");
        }
        // Requests made while it was already open are stale.
        let _ = requests.requested();
    }
}

#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(target_os = "linux")]
mod linux {
    use rd_apps::{Backdrop, SCREEN, card, centred, settings};
    use rd_common::{OS_NAME, OS_VERSION};
    use rd_interfaces::window::{Event, Placement};
    use rd_interfaces::{config, network, storage};
    use rd_service::{Error, connect};
    use rd_ui::theme::Theme;
    use rd_ui::{Canvas, Fonts, Rect, Window};

    fn get(key: &str) -> Result<Option<String>, Error> {
        Ok(connect(config::NAME)?.invoke::<config::Get>(&key.into())?)
    }

    struct Information {
        boot: String,
        interfaces: Vec<network::Interface>,
        volumes: Vec<storage::Volume>,
    }

    fn information() -> Result<Information, Error> {
        let mut interfaces = connect(network::NAME)?.invoke::<network::Interfaces>(&())?;
        interfaces.retain(|i| i.name != "lo");
        interfaces.truncate(3);
        let mut volumes = connect(storage::NAME)?.invoke::<storage::Volumes>(&())?;
        volumes.truncate(3);
        Ok(Information {
            boot: get("boot.count")?.unwrap_or_else(|| "-".into()),
            interfaces,
            volumes,
        })
    }

    /// A titled card with room for `height` pixels of rows. Returns where the rows start.
    fn section(
        canvas: &mut Canvas,
        fonts: &Fonts,
        theme: &Theme,
        title: &str,
        y: &mut u32,
        height: u32,
    ) -> u32 {
        canvas.text(&fonts.semibold, title, 60, *y, 24.0, theme.accent);
        let area = Rect::new(36, *y + 44, 648, height + 32);
        card(canvas, theme, area);
        *y = area.y + area.height + 36;
        area.y + 16
    }

    fn row(canvas: &mut Canvas, fonts: &Fonts, theme: &Theme, y: u32, label: &str, value: &str) {
        canvas.text(&fonts.regular, label, 68, y + 18, 30.0, theme.text);
        let width = fonts.regular.width(value, 28.0);
        canvas.text(
            &fonts.regular,
            value,
            652u32.saturating_sub(width),
            y + 20,
            28.0,
            theme.muted,
        );
    }

    fn draw(
        canvas: &mut Canvas,
        backdrop: &mut Backdrop,
        fonts: &Fonts,
        setting: &str,
        pressed: bool,
    ) -> Result<(), Error> {
        let theme = &Theme::named(Some(setting));
        let found = information()?;
        backdrop.paint(canvas, theme);

        let back = settings::BACK;
        canvas.round(
            back,
            44.0,
            theme.card,
            if pressed { 90 } else { theme.card_alpha },
        );
        canvas.chevron_left(back, theme.text);
        canvas.text(&fonts.semibold, "Settings", 40, 170, 64.0, theme.text);

        let mut y = 280;
        let top = section(canvas, fonts, theme, "About", &mut y, 144);
        row(canvas, fonts, theme, top, OS_NAME, OS_VERSION);
        row(canvas, fonts, theme, top + 72, "Boot number", &found.boot);

        let rows = found.interfaces.len().max(1) as u32;
        let top = section(canvas, fonts, theme, "Network", &mut y, 72 * rows);
        if found.interfaces.is_empty() {
            row(canvas, fonts, theme, top, "No interfaces", "");
        }
        for (at, interface) in (top..).step_by(72).zip(&found.interfaces) {
            let state = if interface.up { "Connected" } else { "Off" };
            row(canvas, fonts, theme, at, &interface.name, state);
        }

        let rows = found.volumes.len() as u32;
        let top = section(canvas, fonts, theme, "Storage", &mut y, 100 * rows);
        for (at, volume) in (top..).step_by(100).zip(&found.volumes) {
            let free = format!(
                "{} MB free of {}",
                volume.available_bytes >> 20,
                volume.total_bytes >> 20
            );
            row(canvas, fonts, theme, at, &volume.mount_point, &free);
            let used = volume.total_bytes.saturating_sub(volume.available_bytes);
            let filled = u128::from(used) * 584 / u128::from(volume.total_bytes.max(1));
            canvas.round(Rect::new(68, at + 72, 584, 12), 6.0, theme.muted, 60);
            let filled = (filled as u32).clamp(12, 584);
            canvas.round(Rect::new(68, at + 72, filled, 12), 6.0, theme.accent, 255);
        }

        canvas.text(&fonts.semibold, "Appearance", 60, 1220, 24.0, theme.accent);
        card(canvas, theme, Rect::new(36, 1268, 648, 128));
        for (area, value, label) in [
            (settings::DARK, "dark", "Dark"),
            (settings::LIGHT, "light", "Light"),
        ] {
            let chosen = value == setting;
            if chosen {
                canvas.round(area, 40.0, theme.accent, 255);
            }
            let colour = if chosen { theme.on_accent } else { theme.muted };
            centred(
                canvas,
                &fonts.semibold,
                label,
                area.x + area.width / 2,
                area.y + 22,
                30.0,
                colour,
            );
        }
        Ok(())
    }

    /// What is kept between openings.
    pub struct Screen {
        fonts: Fonts,
        canvas: Canvas,
        backdrop: Backdrop,
    }

    /// Runs until the Back button.
    pub fn session(kept: &mut Option<Screen>) -> Result<(), Box<dyn std::error::Error>> {
        let (width, height) = SCREEN;
        let Screen {
            fonts,
            canvas,
            backdrop,
        } = match kept {
            Some(screen) => screen,
            none => none.insert(Screen {
                fonts: Fonts::load()?,
                canvas: Canvas::new(width, height),
                backdrop: Backdrop::default(),
            }),
        };
        let mut window = Window::open(Placement {
            x: 0,
            y: 0,
            width,
            height,
        })?;
        let mut theme = match get("ui.theme")?.as_deref() {
            Some("light") => "light",
            _ => "dark",
        };
        draw(canvas, backdrop, fonts, theme, false)?;
        window.show(canvas)?;
        println!("[SETTINGS] opened");

        loop {
            for event in window.next_events()? {
                let Event::Button { x, y, pressed, .. } = event else {
                    continue;
                };
                if settings::BACK.contains(x, y) {
                    if pressed {
                        draw(canvas, backdrop, fonts, theme, true)?;
                        window.show(canvas)?;
                        continue;
                    }
                    window.close()?;
                    println!("[SETTINGS] closed");
                    return Ok(());
                }
                let chosen = if settings::DARK.contains(x, y) {
                    "dark"
                } else if settings::LIGHT.contains(x, y) {
                    "light"
                } else {
                    continue;
                };
                if !pressed && chosen != theme {
                    theme = chosen;
                    connect(config::NAME)?
                        .invoke::<config::Set>(&("ui.theme".into(), theme.into()))?;
                    draw(canvas, backdrop, fonts, theme, false)?;
                    window.show(canvas)?;
                    println!("[SETTINGS] theme = {theme}");
                }
            }
        }
    }
}
