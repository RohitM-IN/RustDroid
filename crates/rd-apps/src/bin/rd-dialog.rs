//! The permission question. The compositor keeps its window above the application that asked,
//! and applications cannot draw there.

#[cfg(target_os = "linux")]
fn main() {
    loop {
        let Err(error) = linux::session();
        println!("[DIALOG] waiting: {error}");
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}

#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(target_os = "linux")]
mod linux {
    use rd_apps::{SCREEN, centred, dialog};
    use rd_interfaces::permissions::{Ask, Decide, NETWORK_STATE, Wait};
    use rd_interfaces::window::{BAR_HEIGHT, Event, Placement};
    use rd_interfaces::{config, permissions};
    use rd_service::{Error, connect};
    use rd_ui::theme::Theme;
    use rd_ui::{Canvas, Fonts, Rect, Window};
    use std::convert::Infallible;
    use std::time::{Duration, Instant};

    /// Presses this soon after it appears were meant for what was there before.
    const SETTLE: Duration = Duration::from_millis(500);

    fn wait(seen: Option<Ask>) -> Result<Option<Ask>, Error> {
        Ok(connect(permissions::NAME)?.invoke::<Wait>(&seen)?)
    }

    fn draw(canvas: &mut Canvas, fonts: &Fonts, theme: &Theme, ask: &Ask) {
        canvas.gradient(theme.top, theme.bottom);
        canvas.round(dialog::CARD, 44.0, theme.card, theme.card_alpha);
        let middle = SCREEN.0 / 2;
        let what = if ask.permission == NETWORK_STATE {
            "your network connections?"
        } else {
            "how much storage you have?"
        };
        let line = format!("Allow {} to see", ask.name);
        centred(
            canvas,
            &fonts.semibold,
            &line,
            middle,
            808,
            36.0,
            theme.text,
        );
        centred(canvas, &fonts.semibold, what, middle, 860, 36.0, theme.text);
        for (area, label, fill, colour) in [
            (dialog::ALLOW, "Allow", theme.accent, theme.on_accent),
            (dialog::DENY, "Don't allow", theme.muted, theme.text),
        ] {
            let alpha = if fill == theme.accent { 255 } else { 60 };
            canvas.round(area, 44.0, fill, alpha);
            let x = area.x + area.width / 2;
            centred(canvas, &fonts.semibold, label, x, area.y + 26, 30.0, colour);
        }
    }

    /// Shows one question until it is answered or withdrawn.
    fn put(fonts: &Fonts, ask: &Ask) -> Result<(), Box<dyn std::error::Error>> {
        let setting = connect(config::NAME)?.invoke::<config::Get>(&config::THEME.into())?;
        let height = SCREEN.1 - BAR_HEIGHT;
        let mut canvas = Canvas::new(SCREEN.0, height);
        draw(&mut canvas, fonts, &Theme::named(setting.as_deref()), ask);
        let mut window = Window::open(Placement {
            x: 0,
            y: 0,
            width: SCREEN.0,
            height,
        })?;
        window.show(&canvas)?;
        println!("[DIALOG] asking {} {}", ask.id, ask.permission);
        let shown = Instant::now();
        let mut pressed: Option<Rect> = None;

        loop {
            for event in window.next_events()? {
                let Event::Button {
                    x,
                    y,
                    pressed: down,
                    ..
                } = event
                else {
                    continue;
                };
                let under = [dialog::ALLOW, dialog::DENY]
                    .into_iter()
                    .find(|a| a.contains(x, y));
                if down {
                    pressed = under.filter(|_| shown.elapsed() >= SETTLE);
                } else if under.is_some() && under == pressed {
                    let allowed = under == Some(dialog::ALLOW);
                    let answer = (ask.uid, ask.permission.clone(), allowed);
                    connect(permissions::NAME)?.invoke::<Decide>(&answer)?;
                    window.close()?;
                    return Ok(());
                }
            }
            if wait(None)?.as_ref() != Some(ask) {
                window.close()?;
                return Ok(());
            }
        }
    }

    pub fn session() -> Result<Infallible, Box<dyn std::error::Error>> {
        let fonts = Fonts::load()?;
        loop {
            // Returns at once when there is a question, and otherwise after a while.
            if let Some(ask) = wait(None)? {
                put(&fonts, &ask)?;
            }
        }
    }
}
