//! System information and settings, shown when the launcher asks.

#[cfg(target_os = "linux")]
fn main() {
    let mut requests = rd_ui::watch_open("settings");
    loop {
        rd_ui::wait_open(&mut requests);
        if let Err(error) = linux::session() {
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
    use rd_apps::{SCREEN, settings};
    use rd_common::{OS_NAME, OS_VERSION};
    use rd_interfaces::window::{Event, Placement};
    use rd_interfaces::{config, network, storage};
    use rd_service::{Error, connect};
    use rd_ui::{Canvas, FONT_PATH, Font, Rect, Window};

    fn get(key: &str) -> Result<Option<String>, Error> {
        Ok(connect(config::NAME)?.invoke::<config::Get>(&key.into())?)
    }

    fn information() -> Result<Vec<String>, Error> {
        let mut lines = vec![
            format!("{OS_NAME} {OS_VERSION}"),
            format!(
                "Boot number: {}",
                get("boot.count")?.as_deref().unwrap_or("-")
            ),
        ];
        let interfaces = connect(network::NAME)?.invoke::<network::Interfaces>(&())?;
        for interface in interfaces {
            let state = if interface.up { "up" } else { "down" };
            lines.push(format!("Network {}: {state}", interface.name));
        }
        for volume in connect(storage::NAME)?.invoke::<storage::Volumes>(&())? {
            lines.push(format!(
                "Storage {}: {} MiB free of {}",
                volume.mount_point,
                volume.available_bytes >> 20,
                volume.total_bytes >> 20
            ));
        }
        Ok(lines)
    }

    fn draw(canvas: &mut Canvas, font: &Font, theme: &str) -> Result<(), Error> {
        let (width, height) = canvas.size();
        canvas.fill(Rect::new(0, 0, width, height), 0xF4_F4F4);
        canvas.fill(settings::BACK, 0x33_6699);
        canvas.text(font, "Back", 80, 42, 28.0, 0xFF_FFFF);
        canvas.text(font, "Settings", 240, 38, 36.0, 0x10_1820);
        for (row, line) in (0..).zip(information()?) {
            canvas.text(font, &line, 40, 130 + row * 44, 26.0, 0x10_1820);
        }
        canvas.fill(settings::THEME, 0x33_6699);
        let label = format!("Theme: {theme}");
        canvas.text(font, &label, 64, 618, 28.0, 0xFF_FFFF);
        Ok(())
    }

    /// Runs until the Back button.
    pub fn session() -> Result<(), Error> {
        let font = Font::load(FONT_PATH)?;
        let (width, height) = SCREEN;
        let mut window = Window::open(Placement {
            x: 0,
            y: 0,
            width,
            height,
        })?;
        let mut canvas = Canvas::new(width, height);
        let mut theme = get("ui.theme")?.unwrap_or_else(|| "blue".into());
        draw(&mut canvas, &font, &theme)?;
        window.show(&canvas)?;
        println!("[SETTINGS] opened");

        loop {
            let Some(Event::Button {
                x,
                y,
                pressed: false,
                ..
            }) = window.next_event()?
            else {
                continue;
            };
            if settings::BACK.contains(x, y) {
                window.close()?;
                println!("[SETTINGS] closed");
                return Ok(());
            }
            if settings::THEME.contains(x, y) {
                theme = if theme == "dark" { "blue" } else { "dark" }.into();
                connect(config::NAME)?
                    .invoke::<config::Set>(&("ui.theme".into(), theme.clone()))?;
                draw(&mut canvas, &font, &theme)?;
                window.show(&canvas)?;
                println!("[SETTINGS] theme = {theme}");
            }
        }
    }
}
