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
    use rd_apps::{SCREEN, launcher, theme_colour};
    use rd_common::OS_NAME;
    use rd_interfaces::config;
    use rd_interfaces::window::{Event, Placement};
    use rd_service::{Error, connect};
    use rd_ui::{Canvas, FONT_PATH, Font, Window, request_open};
    use std::convert::Infallible;

    fn theme() -> Result<u32, Error> {
        let value = connect(config::NAME)?.invoke::<config::Get>(&"ui.theme".into())?;
        Ok(theme_colour(value.as_deref()))
    }

    fn draw(canvas: &mut Canvas, font: &Font, background: u32) {
        let (width, height) = canvas.size();
        canvas.fill(rd_ui::Rect::new(0, 0, width, height), background);
        canvas.text(font, OS_NAME, 40, 36, 44.0, 0xFF_FFFF);
        for (_, label, area) in launcher::TILES {
            canvas.fill(area, 0xE0_E6EE);
            canvas.text(font, label, area.x + 24, area.y + 62, 32.0, 0x10_1820);
        }
    }

    pub fn session() -> Result<Infallible, Error> {
        let font = Font::load(FONT_PATH)?;
        let (width, height) = SCREEN;
        let mut window = Window::open(Placement {
            x: 0,
            y: 0,
            width,
            height,
        })?;
        let mut canvas = Canvas::new(width, height);
        let mut background = theme()?;
        draw(&mut canvas, &font, background);
        window.show(&canvas)?;
        println!("[LAUNCHER] shown");

        loop {
            match window.next_event()? {
                Some(Event::Button {
                    x,
                    y,
                    pressed: false,
                    ..
                }) => {
                    if let Some(name) = launcher::tile_at(x, y) {
                        println!("[LAUNCHER] opening {name}");
                        request_open(name)?;
                    }
                }
                Some(_) => {}
                // Idle: pick up a changed setting.
                None => {
                    let current = theme()?;
                    if current != background {
                        background = current;
                        draw(&mut canvas, &font, background);
                        window.show(&canvas)?;
                    }
                }
            }
        }
    }
}
