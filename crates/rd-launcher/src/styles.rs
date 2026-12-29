//! The home styles: what the first page shows above its applications. Each is drawn once into
//! a picture; the comets apart, as they sweep into place on returning home.

use crate::ribbon::Home;
use rd_interfaces::device::{sized, sizedf};
use rd_ui::across as x;
use rd_ui::theme::{HomeStyle, Theme};
use rd_ui::{Canvas, Fonts, Rect, centred, screen_size};

/// The room above the first page's applications.
pub fn height() -> u32 {
    sized(690)
}

/// A place of the header, across and down.
fn at((across, down): (u32, u32)) -> (u32, u32) {
    (x(across), sized(down))
}

fn rect(across: u32, down: u32, width: u32, height: u32) -> Rect {
    Rect::new(x(across), sized(down), sized(width), sized(height))
}

/// A comet: its centre, radius, where its head rests and its length in turns, and whether it
/// takes the theme's cool colour rather than the accent.
type Comet = ((u32, u32), f32, f32, f32, bool);

fn comets_of(style: HomeStyle, minute: f32) -> Vec<Comet> {
    match style {
        HomeStyle::Ribbon => vec![
            ((360, 330), 236.0, 0.81, 0.4, false),
            ((360, 330), 236.0, 0.19, 0.25, true),
        ],
        HomeStyle::Horizon => vec![
            ((360, 320), 262.0, 0.86, 0.45, false),
            ((360, 320), 244.0, 0.36, 0.35, true),
        ],
        HomeStyle::Monogram => vec![
            ((360, 220), 160.0, 0.9, 0.5, false),
            ((360, 220), 132.0, 0.4, 0.4, true),
        ],
        HomeStyle::Split => vec![
            ((560, 240), 140.0, 0.1, 0.55, false),
            ((560, 240), 104.0, 0.65, 0.45, true),
        ],
        // The head marks the minute, from the top of the dial.
        HomeStyle::Dial => vec![((360, 330), 236.0, minute - 0.25, 0.5, false)],
    }
}

/// The comets, `turned` turns back from where they rest.
pub fn comets(canvas: &mut Canvas, home: &Home, turned: f32) {
    let minute = home.time.get(3..).and_then(|m| m.parse::<f32>().ok());
    for (centre, radius, head, length, cool) in
        comets_of(home.theme.style, minute.unwrap_or(0.0) / 60.0)
    {
        let colour = if cool {
            home.theme.cool
        } else {
            home.theme.accent
        };
        canvas.comet(
            at(centre),
            sizedf(radius),
            sizedf(3.5),
            head - turned,
            length,
            colour,
        );
    }
}

fn network(online: Option<bool>) -> &'static str {
    match online {
        Some(true) => "Online",
        Some(false) => "Offline",
        None => "Unknown",
    }
}

fn free(free_mib: Option<u64>) -> String {
    free_mib.map_or("Unknown".into(), |m| format!("{m} MB"))
}

fn card(canvas: &mut Canvas, theme: &Theme, area: Rect, radius: f32) {
    canvas.shadow(area, radius, sized(20), 40);
    canvas.round(area, radius, theme.card, theme.card_alpha);
}

/// Network and storage in one pill, centred at height `y`.
fn pill(canvas: &mut Canvas, fonts: &Fonts, home: &Home, y: u32) {
    let theme = &home.theme;
    let line = format!("{}  ·  {} free", network(home.online), free(home.free_mib));
    let width = fonts.regular.width(&line, sizedf(26.0)) + sized(88);
    let left = (screen_size().0 - width) / 2;
    card(
        canvas,
        theme,
        Rect::new(left, y, width, sized(64)),
        sizedf(32.0),
    );
    canvas.circle(left + sized(32), y + sized(32), sized(8), theme.accent);
    canvas.text(
        &fonts.regular,
        &line,
        left + sized(54),
        y + sized(16),
        sizedf(26.0),
        theme.text,
    );
}

/// Network and storage as two cards side by side, at height `y`.
fn pair(canvas: &mut Canvas, fonts: &Fonts, home: &Home, y: u32) {
    let theme = &home.theme;
    let shown = [
        ("Network", network(home.online).to_owned(), theme.accent),
        ("Free space", free(home.free_mib), theme.cool),
    ];
    for (column, (title, value, colour)) in (0..).zip(shown) {
        let left = x(36) + column * sized(336);
        let area = Rect::new(left, y, sized(312), sized(150));
        card(canvas, theme, area, sizedf(36.0));
        canvas.circle(left + sized(40), y + sized(46), sized(8), colour);
        canvas.text(
            &fonts.regular,
            title,
            left + sized(60),
            y + sized(30),
            sizedf(26.0),
            theme.muted,
        );
        canvas.text(
            &fonts.semibold,
            &value,
            left + sized(32),
            y + sized(80),
            sizedf(38.0),
            theme.text,
        );
    }
}

fn time_and_date(canvas: &mut Canvas, fonts: &Fonts, home: &Home, y: u32, size: f32) {
    let theme = &home.theme;
    let middle = screen_size().0 / 2;
    centred(
        canvas,
        &fonts.semibold,
        &home.time,
        middle,
        y,
        size,
        theme.text,
    );
    let below = y + (size * 1.2) as u32;
    centred(
        canvas,
        &fonts.regular,
        &home.date,
        middle,
        below,
        sizedf(28.0),
        theme.muted,
    );
}

/// Everything but the comets.
pub fn header(canvas: &mut Canvas, fonts: &Fonts, home: &Home) {
    let theme = &home.theme;
    match theme.style {
        HomeStyle::Ribbon => {
            canvas.ring(at((360, 330)), sizedf(236.0), sizedf(1.0), theme.muted, 40);
            time_and_date(canvas, fonts, home, sized(250), sizedf(140.0));
            pill(canvas, fonts, home, sized(600));
        }
        HomeStyle::Horizon => {
            let disc = rect(150, 110, 420, 420);
            canvas.shadow(disc, sizedf(210.0), sized(36), 60);
            canvas.round(disc, sizedf(210.0), theme.card, theme.card_alpha);
            time_and_date(canvas, fonts, home, sized(240), sizedf(124.0));
            pill(canvas, fonts, home, sized(612));
        }
        HomeStyle::Monogram => {
            canvas.ring(at((360, 220)), sizedf(160.0), sizedf(1.0), theme.muted, 40);
            canvas.monogram(at((360, 220)), theme.text, theme.accent);
            time_and_date(canvas, fonts, home, sized(416), sizedf(104.0));
            let welcome = "Welcome to RustDroid";
            centred(
                canvas,
                &fonts.semibold,
                welcome,
                x(360),
                sized(616),
                sizedf(28.0),
                theme.accent,
            );
        }
        HomeStyle::Split => {
            canvas.text(
                &fonts.semibold,
                &home.time,
                x(44),
                sized(150),
                sizedf(130.0),
                theme.text,
            );
            canvas.text(
                &fonts.regular,
                &home.date,
                x(52),
                sized(314),
                sizedf(28.0),
                theme.muted,
            );
            pair(canvas, fonts, home, sized(508));
        }
        HomeStyle::Dial => {
            canvas.ring(at((360, 330)), sizedf(236.0), sizedf(1.0), theme.muted, 40);
            for tick in 0u8..60 {
                let (sin, cos) = (f32::from(tick) / 60.0 * std::f32::consts::TAU).sin_cos();
                let (cx, cy) = at((360, 330));
                let out = |r: f32| {
                    let (dx, dy) = (sizedf(r) * sin, sizedf(r) * cos);
                    ((cx as f32 + dx) as u32, (cy as f32 - dy) as u32)
                };
                let (tick_x, tick_y) = out(262.0);
                let size = if tick % 5 == 0 { 4 } else { 2 };
                canvas.circle(tick_x, tick_y, sized(size), theme.muted);
            }
            time_and_date(canvas, fonts, home, sized(244), sizedf(128.0));
            pill(canvas, fonts, home, sized(612));
        }
    }
}
