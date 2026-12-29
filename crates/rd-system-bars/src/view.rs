//! What the status bar, the Home bar and the panel pulled down from the top look like.

use rd_interfaces::device::{sized, sizedf};
use rd_interfaces::notifications::Notification;
use rd_interfaces::power::Battery;
use rd_interfaces::window::{bar_height, status_height};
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
    (screen_size().0, screen_size().1 - bar_height())
}
/// A row of the panel, as wide as the screen but for its margins.
fn row(top: u32, height: u32) -> Rect {
    let width = screen_size().0.saturating_sub(sized(72));
    Rect::new(sized(36), sized(top), width, sized(height))
}

/// The left or the right of the two tiles.
fn half(right: bool) -> Rect {
    let row = row(260, 152);
    let width = row.width.saturating_sub(sized(24)) / 2;
    let x = if right {
        row.x + width + sized(24)
    } else {
        row.x
    };
    Rect::new(x, row.y, width, row.height)
}

pub fn network() -> Rect {
    half(false)
}

pub fn dark() -> Rect {
    half(true)
}

pub fn settings() -> Rect {
    row(436, 112)
}

pub fn lock_button() -> Rect {
    row(572, 112)
}

/// How many notifications the panel has room for.
pub const CARDS: usize = 4;
/// The part of a card's right end that takes it away.
pub fn cross() -> u32 {
    sized(96)
}

/// Where the notification at this place in the list is shown.
pub fn card(at: usize) -> Rect {
    let area = row(720, 0);
    let top = area.y + at as u32 * notices::card_step();
    Rect::new(area.x, top, area.width, notices::card_height())
}

/// A wired network: one box above two, joined.
fn network_icon(canvas: &mut Canvas, x: u32, y: u32, colour: u32) {
    let at = |across, down| (x + sized(across), y + sized(down));
    let bar = |(x, y), width, height| Rect::new(x, y, sized(width), sized(height));
    canvas.round(bar(at(8, 0), 10, 9), sizedf(2.0), colour, 255);
    canvas.fill(bar(at(12, 9), 2, 5), colour);
    canvas.fill(bar(at(4, 13), 18, 2), colour);
    for left in [0, 16] {
        canvas.fill(bar(at(left + 4, 14), 2, 4), colour);
        canvas.round(bar(at(left, 17), 10, 9), sizedf(2.0), colour, 255);
    }
}

/// How far down the status bar's contents start, to be in the middle of it.
fn down() -> u32 {
    status_height().saturating_sub(sized(44)) / 2
}

/// The battery's charge, as a figure and a filled outline ending at `right`.
fn battery_level(canvas: &mut Canvas, fonts: &Fonts, theme: &Theme, battery: Battery, right: u32) {
    let top = down() + sized(13);
    let body = Rect::new(right - sized(36), top, sized(32), sized(18));
    canvas.round(body, sizedf(4.0), theme.muted, 255);
    let tip = Rect::new(right - sized(4), top + sized(5), sized(4), sized(8));
    canvas.fill(tip, theme.muted);
    let filled = sized(28) * u32::from(battery.percent) / 100;
    let inside = Rect::new(body.x + sized(2), body.y + sized(2), filled, sized(14));
    canvas.fill(inside, theme.text);
    let sign = if battery.charging { "+" } else { "" };
    let figure = format!("{sign}{}%", battery.percent);
    let size = sizedf(22.0);
    let width = fonts.semibold.width(&figure, size);
    let x = body.x - sized(8) - width;
    canvas.text(
        &fonts.semibold,
        &figure,
        x,
        down() + sized(9),
        size,
        theme.text,
    );
}

pub fn status(canvas: &mut Canvas, fonts: &Fonts, theme: &Theme, status: &Status) {
    canvas.fill(Rect::new(0, 0, screen_size().0, status_height()), theme.top);
    canvas.text(
        &fonts.semibold,
        &status.time,
        sized(32),
        down() + sized(8),
        sizedf(24.0),
        theme.text,
    );
    let colour = if status.address.is_some() {
        theme.text
    } else {
        theme.muted
    };
    if status.notified {
        let after = sized(32) + fonts.semibold.width(&status.time, sizedf(24.0));
        let middle = status_height() / 2;
        canvas.circle(after + sized(24), middle, sized(6), theme.accent);
    }
    if let Some(battery) = status.battery {
        battery_level(canvas, fonts, theme, battery, screen_size().0 - sized(24));
    }
    // Left of the battery, where there is one.
    let from_right = if status.battery.is_some() { 180 } else { 58 };
    let x = screen_size().0 - sized(from_right);
    network_icon(canvas, x, down() + sized(9), colour);
    if status.address.is_none() {
        canvas.text(
            &fonts.semibold,
            "!",
            x + sized(32),
            down() + sized(8),
            sizedf(24.0),
            colour,
        );
    }
}

pub fn home_bar(canvas: &mut Canvas, theme: &Theme, pressed: bool) {
    let (width, height) = canvas.size();
    canvas.fill(Rect::new(0, 0, width, height), theme.bottom);
    let pill = Rect::new(
        width.saturating_sub(sized(220)) / 2,
        (height / 2).saturating_sub(sized(6)),
        sized(220),
        sized(12),
    );
    let colour = if pressed { theme.accent } else { theme.text };
    canvas.round(pill, sizedf(6.0), colour, 255);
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
        canvas.round(area, sizedf(44.0), theme.accent, 255);
        (theme.on_accent, theme.on_accent)
    } else {
        canvas.round(area, sizedf(44.0), theme.card, theme.card_alpha);
        (theme.text, theme.muted)
    };
    let x = area.x + sized(36);
    canvas.text(
        &fonts.semibold,
        title,
        x,
        area.y + sized(40),
        sizedf(30.0),
        ink,
    );
    canvas.text(
        &fonts.regular,
        detail,
        x,
        area.y + sized(86),
        sizedf(24.0),
        faint,
    );
}

pub fn panel(
    canvas: &mut Canvas,
    fonts: &Fonts,
    theme: &Theme,
    status: &Status,
    shown: &[Notification],
) {
    canvas.gradient(theme.top, theme.bottom);
    canvas.text(
        &fonts.semibold,
        &status.time,
        sized(40),
        sized(56),
        sizedf(96.0),
        theme.text,
    );
    canvas.text(
        &fonts.regular,
        &status.date,
        sized(44),
        sized(180),
        sizedf(28.0),
        theme.muted,
    );
    let network = status.address.as_deref();
    tile(
        canvas,
        fonts,
        theme,
        self::network(),
        network.is_some(),
        match &status.wifi {
            Some(name) => ("Wi-Fi", name.as_str()),
            None => ("Ethernet", network.unwrap_or("Not connected")),
        },
    );
    let dark = !theme.is_light();
    let detail = if dark { "On" } else { "Off" };
    tile(
        canvas,
        fonts,
        theme,
        self::dark(),
        dark,
        ("Dark theme", detail),
    );
    let middle = screen_size().0 / 2;
    for (area, label) in [(settings(), "Settings"), (lock_button(), "Lock screen")] {
        canvas.round(area, sizedf(56.0), theme.card, theme.card_alpha);
        let y = area.y + sized(38);
        centred(
            canvas,
            &fonts.semibold,
            label,
            middle,
            y,
            sizedf(30.0),
            theme.text,
        );
    }
    for (at, notice) in shown.iter().take(CARDS).enumerate() {
        let area = card(at);
        notices::card(canvas, fonts, theme, area, cross(), notice);
        let x = area.x + area.width - cross() / 2;
        let (y, ink) = (area.y + sized(44), theme.muted);
        centred(canvas, &fonts.regular, "\u{d7}", x, y, sizedf(36.0), ink);
    }
    // The handle that says it is pushed back up.
    let handle = Rect::new(
        middle.saturating_sub(sized(60)),
        panel_size().1 - sized(40),
        sized(120),
        sized(8),
    );
    canvas.round(handle, sizedf(4.0), theme.muted, 255);
}
