//! The question on screen and the answer given.

use crate::layout as dialog;
use rd_interfaces::device::{sized, sizedf};
use rd_interfaces::permissions;
use rd_interfaces::permissions::{Answer, Ask, Decide, NETWORK_STATE, Wait};
use rd_interfaces::window::{Event, Placement, bar_height};
use rd_service::{Error, connect};
use rd_ui::theme::{self, Theme};
use rd_ui::{Canvas, Fonts, Rect, Window, centred, screen_size};
use std::convert::Infallible;
use std::time::{Duration, Instant};

/// How much of the application behind is hidden, out of 255.
const DIM: u8 = 150;
/// Presses this soon after it appears were meant for what was there before.
const SETTLE: Duration = Duration::from_millis(500);

fn wait(seen: Option<Ask>) -> Result<Option<Ask>, Error> {
    Ok(connect(permissions::NAME)?.invoke::<Wait>(&seen)?)
}

fn draw(canvas: &mut Canvas, fonts: &Fonts, theme: &Theme, ask: &Ask) {
    // The theme's card colour, made solid.
    canvas.gradient(theme.top, theme.top);
    canvas.round(dialog::card(), 0.0, theme.card, theme.card_alpha);
    let middle = screen_size().0 / 2;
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
        sized(740),
        sizedf(36.0),
        theme.text,
    );
    centred(
        canvas,
        &fonts.semibold,
        what,
        middle,
        sized(792),
        sizedf(36.0),
        theme.text,
    );
    for (area, label, _) in answers() {
        let (fill, alpha, colour) = if area == dialog::always() {
            (theme.accent, 255, theme.on_accent)
        } else {
            (theme.muted, 60, theme.text)
        };
        canvas.round(area, sizedf(44.0), fill, alpha);
        let x = area.x + area.width / 2;
        centred(
            canvas,
            &fonts.semibold,
            label,
            x,
            area.y + sized(26),
            sizedf(30.0),
            colour,
        );
    }
    canvas.veil(dialog::card(), sizedf(44.0), DIM);
}

fn answers() -> [(Rect, &'static str, Answer); 3] {
    [
        (dialog::always(), "Allow always", Answer::Always),
        (dialog::once(), "Allow one time", Answer::Once),
        (dialog::deny(), "Don't allow", Answer::Deny),
    ]
}

/// Shows one question until it is answered or withdrawn.
fn put(fonts: &Fonts, ask: &Ask) -> Result<(), Box<dyn std::error::Error>> {
    let height = screen_size().1 - bar_height();
    let mut canvas = Canvas::new(screen_size().0, height);
    draw(&mut canvas, fonts, &theme::current()?, ask);
    let mut window = Window::open(Placement {
        x: 0,
        y: 0,
        width: screen_size().0,
        height,
    })?;
    window.show(&canvas)?;
    println!("[DIALOG] asking {} {}", ask.id, ask.permission);
    let shown = Instant::now();
    let mut pressed: Option<(Rect, Answer)> = None;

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
            let under = answers()
                .into_iter()
                .find(|(area, ..)| area.contains(x, y))
                .map(|(area, _, answer)| (area, answer));
            if down {
                pressed = under.filter(|_| shown.elapsed() >= SETTLE);
            } else if let Some((_, answer)) = under.filter(|_| under == pressed) {
                let answer = (ask.uid, ask.permission.clone(), answer);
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
