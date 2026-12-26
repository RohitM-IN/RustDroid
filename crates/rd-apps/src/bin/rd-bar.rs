//! The bar along the bottom of the screen. The compositor keeps it above every application, so
//! there is always a way home that nothing can cover or imitate.

#[cfg(target_os = "linux")]
fn main() {
    loop {
        let Err(error) = linux::session();
        println!("[BAR] waiting: {error}");
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}

#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(target_os = "linux")]
mod linux {
    use rd_apps::SCREEN;
    use rd_interfaces::window::{BAR_HEIGHT, Event, Placement};
    use rd_interfaces::{apps, config};
    use rd_service::{Error, connect};
    use rd_ui::theme::Theme;
    use rd_ui::{Canvas, Rect, Window};
    use std::convert::Infallible;

    fn theme() -> Result<Theme, Error> {
        let setting = connect(config::NAME)?.invoke::<config::Get>(&"ui.theme".into())?;
        Ok(Theme::named(setting.as_deref()))
    }

    fn draw(canvas: &mut Canvas, theme: &Theme, pressed: bool) {
        let (width, height) = canvas.size();
        canvas.fill(Rect::new(0, 0, width, height), theme.bottom);
        let pill = Rect::new((width - 220) / 2, height / 2 - 6, 220, 12);
        let colour = if pressed { theme.accent } else { theme.text };
        canvas.round(pill, 6.0, colour, 255);
    }

    pub fn session() -> Result<Infallible, Error> {
        let mut window = Window::open(Placement {
            x: 0,
            y: SCREEN.1 - BAR_HEIGHT,
            width: SCREEN.0,
            height: BAR_HEIGHT,
        })?;
        let mut canvas = Canvas::new(SCREEN.0, BAR_HEIGHT);
        let (mut shown, mut pressed) = (theme()?, false);
        draw(&mut canvas, &shown, pressed);
        window.show(&canvas)?;
        println!("[BAR] shown");

        loop {
            let events = window.next_events()?;
            let mut next = (shown, pressed);
            if events.is_empty() {
                next.0 = theme()?;
            }
            for event in events {
                let Event::Button { pressed: down, .. } = event else {
                    continue;
                };
                next.1 = down;
                if !down {
                    connect(apps::NAME)?.invoke::<apps::Home>(&())?;
                }
            }
            if next != (shown, pressed) {
                (shown, pressed) = next;
                draw(&mut canvas, &shown, pressed);
                window.show(&canvas)?;
            }
        }
    }
}
