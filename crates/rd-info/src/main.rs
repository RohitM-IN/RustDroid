//! Device info: an application that needs both permissions. It asks when the user first wants
//! the figures, and copes with being told no, or with that changing later.

#[cfg(target_os = "linux")]
fn main() {
    let mut wanted = [false; 2];
    loop {
        // Fails while the compositor is away; a new session creates a new window.
        let Err(error) = linux::session(&mut wanted);
        println!("[INFO] waiting: {error}");
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}

#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(target_os = "linux")]
mod linux {
    use rd_interfaces::permissions::{NETWORK_STATE, Request, STORAGE_INFO, State};
    use rd_interfaces::window::{BAR_HEIGHT, Event, Placement};
    use rd_interfaces::{config, network, permissions, storage};
    use rd_service::{Error, connect};
    use rd_ui::theme::Theme;
    use rd_ui::{Canvas, Fonts, Rect, Window};
    use std::convert::Infallible;

    const WIDTH: u32 = 720;
    const HEIGHT: u32 = 1440 - BAR_HEIGHT;
    const CARDS: [(&str, &str, u32); 2] = [
        (NETWORK_STATE, "Network", 180),
        (STORAGE_INFO, "Storage", 580),
    ];

    const fn button(top: u32) -> Rect {
        Rect::new(68, top + 240, 584, 88)
    }

    /// What one card says.
    #[derive(Clone, PartialEq)]
    enum Shown {
        NotAsked,
        Asking,
        Refused,
        Figures(Vec<String>),
    }

    fn figures(permission: &str) -> Result<Vec<String>, Error> {
        Ok(if permission == NETWORK_STATE {
            let found = connect(network::NAME)?.invoke::<network::Interfaces>(&())?;
            found
                .iter()
                .filter(|i| i.name != "lo")
                .take(3)
                .map(|i| format!("{}: {}", i.name, if i.up { "connected" } else { "off" }))
                .collect()
        } else {
            let found = connect(storage::NAME)?.invoke::<storage::Volumes>(&())?;
            found
                .iter()
                .take(3)
                .map(|v| format!("{}: {} MB free", v.mount_point, v.available_bytes >> 20))
                .collect()
        })
    }

    /// Asks for the permission, which may put a question to the user, and reads what it allows.
    fn read(permission: &str) -> Result<Shown, Error> {
        let state = connect(permissions::NAME)?.invoke::<Request>(&permission.to_owned())?;
        Ok(match state {
            State::Granted => Shown::Figures(figures(permission)?),
            State::Denied => Shown::Refused,
            State::Undecided => Shown::Asking,
        })
    }

    fn theme() -> Theme {
        let setting = connect(config::NAME)
            .and_then(|mut c| Ok(c.invoke::<config::Get>(&config::THEME.into())?));
        Theme::named(setting.ok().flatten().as_deref())
    }

    fn draw(canvas: &mut Canvas, fonts: &Fonts, theme: &Theme, shown: &[Shown; 2]) {
        canvas.gradient(theme.top, theme.bottom);
        canvas.text(&fonts.semibold, "Device info", 40, 66, 48.0, theme.text);
        for ((_, title, top), shown) in CARDS.into_iter().zip(shown) {
            canvas.round(
                Rect::new(36, top, 648, 360),
                36.0,
                theme.card,
                theme.card_alpha,
            );
            canvas.text(&fonts.semibold, title, 68, top + 32, 32.0, theme.accent);
            let lines = match shown {
                Shown::NotAsked => vec!["Not shown yet".to_owned()],
                Shown::Asking => vec!["Waiting for your answer".to_owned()],
                Shown::Refused => vec![
                    "Not allowed".to_owned(),
                    "You can change this in Settings.".to_owned(),
                ],
                Shown::Figures(lines) => lines.clone(),
            };
            for (at, line) in (top + 92..).step_by(44).zip(&lines) {
                canvas.text(&fonts.regular, line, 68, at, 28.0, theme.text);
            }
            let area = button(top);
            canvas.round(area, 44.0, theme.accent, 255);
            let label = format!("Show {}", title.to_lowercase());
            let x = area.x + (area.width - fonts.semibold.width(&label, 30.0)) / 2;
            canvas.text(
                &fonts.semibold,
                &label,
                x,
                area.y + 26,
                30.0,
                theme.on_accent,
            );
        }
    }

    pub fn session(wanted: &mut [bool; 2]) -> Result<Infallible, Box<dyn std::error::Error>> {
        let fonts = Fonts::load()?;
        let mut canvas = Canvas::new(WIDTH, HEIGHT);
        let mut window = Window::open(Placement {
            x: 0,
            y: 0,
            width: WIDTH,
            height: HEIGHT,
        })?;
        let mut shown = [Shown::NotAsked, Shown::NotAsked];
        let mut look = theme();
        draw(&mut canvas, &fonts, &look, &shown);
        window.show(&canvas)?;
        println!("[INFO] opened");
        let mut visible = true;

        loop {
            let before = (look, shown.clone());
            let mut refresh = [false; 2];
            for event in window.next_events()? {
                match event {
                    Event::Visible { visible: now, .. } => {
                        visible = now;
                        // Permissions and theme may have changed while away.
                        if now {
                            look = theme();
                            refresh = *wanted;
                        }
                    }
                    Event::Button {
                        x,
                        y,
                        pressed: false,
                        ..
                    } => {
                        for (i, (_, _, top)) in CARDS.iter().enumerate() {
                            if button(*top).contains(x, y) {
                                wanted[i] = true;
                                refresh[i] = true;
                            }
                        }
                    }
                    _ => {}
                }
            }
            for (i, (permission, title, _)) in CARDS.iter().enumerate() {
                // While a question is open, look for the answer.
                if refresh[i] || (visible && shown[i] == Shown::Asking) {
                    shown[i] = read(permission)?;
                    let title = title.to_lowercase();
                    match shown[i] {
                        Shown::Figures(_) => println!("[INFO] {title}: granted"),
                        Shown::Refused => println!("[INFO] {title}: denied"),
                        _ => {}
                    }
                }
            }
            if before != (look, shown.clone()) {
                draw(&mut canvas, &fonts, &look, &shown);
                window.show(&canvas)?;
            }
        }
    }
}
