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
    use rd_interfaces::permissions::{NETWORK_STATE, Request, STORAGE_INFO, State, Status};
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
        /// And whether asking again would do nothing.
        Refused(bool),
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

    /// Reads what the permission allows. With `ask`, the user is first asked if need be.
    fn read(permission: &str, ask: bool) -> Result<Shown, Error> {
        let mut service = connect(permissions::NAME)?;
        let name = permission.to_owned();
        let state = if ask {
            service.invoke::<Request>(&name)?
        } else {
            service.invoke::<Status>(&name)?
        };
        Ok(match state {
            State::Granted | State::Once => Shown::Figures(figures(permission)?),
            // Asked, and answered without a question: the user will not be asked again.
            State::Denied => Shown::Refused(ask),
            State::Asking => Shown::Asking,
            State::Undecided => Shown::NotAsked,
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
                Shown::Refused(blocked) => vec![
                    "Not allowed".to_owned(),
                    if *blocked {
                        "You can change this in Settings.".to_owned()
                    } else {
                        "Tap below to be asked again.".to_owned()
                    },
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
            // For each card: whether to look again, and whether the user may be asked.
            let mut refresh = [None; 2];
            for event in window.next_events()? {
                match event {
                    Event::Visible { visible: now, .. } => {
                        visible = now;
                        // Permissions and theme may have changed while away.
                        if now {
                            look = theme();
                            refresh = wanted.map(|w| w.then_some(false));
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
                                refresh[i] = Some(true);
                            }
                        }
                    }
                    _ => {}
                }
            }
            for (i, (permission, title, _)) in CARDS.iter().enumerate() {
                // While a question is open, look for the answer.
                let waiting = visible && shown[i] == Shown::Asking;
                let Some(ask) = refresh[i].or(waiting.then_some(false)) else {
                    continue;
                };
                let now = read(permission, ask)?;
                if now != shown[i] || ask {
                    let title = title.to_lowercase();
                    match now {
                        Shown::Figures(_) => println!("[INFO] {title}: granted"),
                        Shown::Refused(true) => println!("[INFO] {title}: blocked"),
                        Shown::Refused(false) => println!("[INFO] {title}: denied"),
                        Shown::NotAsked => println!("[INFO] {title}: not allowed now"),
                        Shown::Asking => {}
                    }
                }
                shown[i] = now;
            }
            if before != (look, shown.clone()) {
                draw(&mut canvas, &fonts, &look, &shown);
                window.show(&canvas)?;
            }
        }
    }
}
