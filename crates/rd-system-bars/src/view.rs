//! What the status bar, the Home bar and the panel pulled down from the top look like.

use rd_interfaces::notifications::Notification;
use rd_interfaces::power::Battery;
use rd_interfaces::window::{BAR_HEIGHT, STATUS_HEIGHT};
use rd_ui::notices;
use rd_ui::theme::Theme;
use rd_ui::{Canvas, Fonts, Rect, centred, screen_size};

/// What the status bar and the panel report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    pub time: String,
    pub date: String,
    /// The address of the network, if there is one.
    pub address: Option<String>,
    /// The Wi-Fi network joined.
    pub wifi: Option<String>,
    pub battery: Option<Battery>,
    /// Whether there is any notification.
    pub notified: bool,
}

/// The panel covers everything above the Home bar.
pub fn panel_size() -> (u32, u32) {
    (screen_size().0, screen_size().1 - BAR_HEIGHT)
}
pub const NETWORK: Rect = Rect::new(36, 260, 312, 152);
pub const DARK: Rect = Rect::new(372, 260, 312, 152);
pub const SETTINGS: Rect = Rect::new(36, 436, 648, 112);
pub const LOCK: Rect = Rect::new(36, 572, 648, 112);
/// How many notifications the panel has room for.
pub const CARDS: usize = 4;
/// The part of a card's right end that takes it away.
pub const CROSS: u32 = 96;

/// Where the notification at this place in the list is shown.
pub fn card(at: usize) -> Rect {
    Rect::new(36, 720 + at as u32 * notices::STEP, 648, notices::CARD)
}

/// A wired network: one box above two, joined.
fn network_icon(canvas: &mut Canvas, x: u32, y: u32, colour: u32) {
    canvas.round(Rect::new(x + 8, y, 10, 9), 2.0, colour, 255);
    canvas.fill(Rect::new(x + 12, y + 9, 2, 5), colour);
    canvas.fill(Rect::new(x + 4, y + 13, 18, 2), colour);
    for left in [x, x + 16] {
        canvas.fill(Rect::new(left + 4, y + 14, 2, 4), colour);
        canvas.round(Rect::new(left, y + 17, 10, 9), 2.0, colour, 255);
    }
}

/// The battery's charge, as a figure and a filled outline ending at `right`.
fn battery_level(canvas: &mut Canvas, fonts: &Fonts, theme: &Theme, battery: Battery, right: u32) {
    let body = Rect::new(right - 36, 13, 32, 18);
    canvas.round(body, 4.0, theme.muted, 255);
    canvas.fill(Rect::new(right - 4, 18, 4, 8), theme.muted);
    let filled = 28 * u32::from(battery.percent) / 100;
    canvas.fill(Rect::new(body.x + 2, body.y + 2, filled, 14), theme.text);
    let sign = if battery.charging { "+" } else { "" };
    let figure = format!("{sign}{}%", battery.percent);
    let width = fonts.semibold.width(&figure, 22.0);
    let x = body.x - 8 - width;
    canvas.text(&fonts.semibold, &figure, x, 9, 22.0, theme.text);
}

pub fn status(canvas: &mut Canvas, fonts: &Fonts, theme: &Theme, status: &Status) {
    canvas.fill(Rect::new(0, 0, screen_size().0, STATUS_HEIGHT), theme.top);
    canvas.text(&fonts.semibold, &status.time, 32, 8, 24.0, theme.text);
    let colour = if status.address.is_some() {
        theme.text
    } else {
        theme.muted
    };
    if status.notified {
        let after = 32 + fonts.semibold.width(&status.time, 24.0);
        canvas.circle(after + 24, STATUS_HEIGHT / 2, 6, theme.accent);
    }
    if let Some(battery) = status.battery {
        battery_level(canvas, fonts, theme, battery, screen_size().0 - 24);
    }
    // Left of the battery, where there is one.
    let x = screen_size().0 - if status.battery.is_some() { 180 } else { 58 };
    network_icon(canvas, x, 9, colour);
    if status.address.is_none() {
        canvas.text(&fonts.semibold, "!", x + 32, 8, 24.0, colour);
    }
}

pub fn home_bar(canvas: &mut Canvas, theme: &Theme, pressed: bool) {
    let (width, height) = canvas.size();
    canvas.fill(Rect::new(0, 0, width, height), theme.bottom);
    let pill = Rect::new((width - 220) / 2, height / 2 - 6, 220, 12);
    let colour = if pressed { theme.accent } else { theme.text };
    canvas.round(pill, 6.0, colour, 255);
}

/// A rounded tile, filled with the accent when what it stands for is on.
fn tile(
    canvas: &mut Canvas,
    fonts: &Fonts,
    theme: &Theme,
    area: Rect,
    on: bool,
    (title, detail): (&str, &str),
) {
    let (ink, faint) = if on {
        canvas.round(area, 44.0, theme.accent, 255);
        (theme.on_accent, theme.on_accent)
    } else {
        canvas.round(area, 44.0, theme.card, theme.card_alpha);
        (theme.text, theme.muted)
    };
    let x = area.x + 36;
    canvas.text(&fonts.semibold, title, x, area.y + 40, 30.0, ink);
    canvas.text(&fonts.regular, detail, x, area.y + 86, 24.0, faint);
}

pub fn panel(
    canvas: &mut Canvas,
    fonts: &Fonts,
    theme: &Theme,
    status: &Status,
    shown: &[Notification],
) {
    canvas.gradient(theme.top, theme.bottom);
    canvas.text(&fonts.semibold, &status.time, 40, 56, 96.0, theme.text);
    canvas.text(&fonts.regular, &status.date, 44, 180, 28.0, theme.muted);
    let network = status.address.as_deref();
    tile(
        canvas,
        fonts,
        theme,
        NETWORK,
        network.is_some(),
        match &status.wifi {
            Some(name) => ("Wi-Fi", name.as_str()),
            None => ("Ethernet", network.unwrap_or("Not connected")),
        },
    );
    let dark = !theme.is_light();
    let detail = if dark { "On" } else { "Off" };
    tile(canvas, fonts, theme, DARK, dark, ("Dark theme", detail));
    let middle = screen_size().0 / 2;
    for (area, label) in [(SETTINGS, "Settings"), (LOCK, "Lock screen")] {
        canvas.round(area, 56.0, theme.card, theme.card_alpha);
        let y = area.y + 38;
        centred(canvas, &fonts.semibold, label, middle, y, 30.0, theme.text);
    }
    for (at, notice) in shown.iter().take(CARDS).enumerate() {
        let area = card(at);
        notices::card(canvas, fonts, theme, area, CROSS, notice);
        let x = area.x + area.width - CROSS / 2;
        let (y, ink) = (area.y + 44, theme.muted);
        centred(canvas, &fonts.regular, "\u{d7}", x, y, 36.0, ink);
    }
    // The handle that says it is pushed back up.
    let handle = Rect::new(middle - 60, panel_size().1 - 40, 120, 8);
    canvas.round(handle, 4.0, theme.muted, 255);
}
