//! What the status bar, the Home bar and the panel pulled down from the top look like.

use rd_interfaces::audio::Playback;
use rd_interfaces::device::{sized, sizedf};
use rd_interfaces::network;
use rd_interfaces::notifications::Notification;
use rd_interfaces::power::Battery;
use rd_interfaces::window::{bar_height, status_height};
use rd_ui::icons::AppIcon;
use rd_ui::notices;
use rd_ui::quick::{self, Symbol};
use rd_ui::theme::Theme;
use rd_ui::{Canvas, Fonts, Ink, Rect, across, centred, screen_size};

/// What the status bar and the panel report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    pub time: String,
    pub date: String,
    /// The address of the network, if there is one.
    pub address: Option<String>,
    /// Whether Wi-Fi is switched on. `None` if the device has none.
    pub radio: Option<bool>,
    pub modes: network::Modes,
    /// The Wi-Fi network joined.
    pub wifi: Option<String>,
    /// Its signal in dBm.
    pub signal: i32,
    pub battery: Option<Battery>,
    /// What is playing and how loud. `None` if there is no audio service.
    pub playback: Option<Playback>,
    /// The applications with a notification, newest first, as the status bar shows them.
    pub waiting: Vec<Waiting>,
    /// Whether any alarm or timer is set.
    pub alarm: bool,
    /// How bright the screen is, in percent.
    pub brightness: u8,
}

/// An application with a notification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Waiting {
    pub id: String,
    pub name: String,
    pub icon: String,
}

/// How many applications' icons the status bar has room for; a dot stands for any more.
const ICONS: usize = 3;

/// The panel covers everything above the Home bar.
pub fn panel_size() -> (u32, u32) {
    (screen_size().0, screen_size().1 - bar_height())
}

/// What a finger can reach on the panel, apart from notifications.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    Settings,
    Edit,
    More,
    Network,
    /// The round button on the network's card that switches Wi-Fi.
    Wifi,
    Data,
    Airplane,
    Previous,
    Play,
    Next,
    Music,
    Vibrate,
    Mute,
    Disturb,
    Volume,
    Brightness,
    Bluetooth,
    Rotate,
    Flashlight,
    Location,
    Hotspot,
    Calculator,
    Dark,
    Lock,
}

/// A part of the panel, placed for a screen 720 wide.
fn part(x: u32, y: u32, width: u32, height: u32) -> Rect {
    rd_ui::rect(x, y, width, height)
}

/// A button `side` across about a point of such a screen.
fn about(x: u32, y: u32, side: u32) -> Rect {
    quick::square((across(x), sized(y)), sized(side))
}

/// The square tiles, four to a row.
const TILES: [(Control, Symbol, &str); 8] = [
    (Control::Bluetooth, Symbol::Bluetooth, "Bluetooth"),
    (Control::Rotate, Symbol::Rotate, "Auto-rotate"),
    (Control::Flashlight, Symbol::Flashlight, "Flashlight"),
    (Control::Location, Symbol::Location, "Location"),
    (Control::Hotspot, Symbol::Hotspot, "Hotspot"),
    (Control::Calculator, Symbol::Calculator, "Calculator"),
    (Control::Dark, Symbol::Theme, "Dark theme"),
    (Control::Lock, Symbol::Lock, "Lock screen"),
];

fn connections() -> Rect {
    part(36, 164, 312, 268)
}

fn music() -> Rect {
    part(372, 164, 312, 268)
}

pub fn volume() -> Rect {
    part(372, 450, 147, 234)
}

/// Where a control is.
pub fn area(control: Control) -> Rect {
    match control {
        Control::Settings => about(500, 84, 68),
        Control::Edit => about(578, 84, 68),
        Control::More => about(656, 84, 68),
        Control::Network => part(36, 164, 312, 134),
        Control::Wifi => about(108, 230, 92),
        Control::Data => about(108, 364, 92),
        Control::Airplane => about(264, 364, 92),
        Control::Previous => about(428, 380, 80),
        Control::Play => about(528, 380, 80),
        Control::Next => about(628, 380, 80),
        Control::Music => music(),
        Control::Vibrate => about(108, 504, 84),
        Control::Mute => about(276, 504, 84),
        Control::Disturb => part(36, 576, 312, 108),
        Control::Volume => volume(),
        Control::Brightness => part(537, 450, 147, 234),
        tile => {
            let at = TILES.iter().position(|t| t.0 == tile).unwrap_or(0) as u32;
            about(117 + at % 4 * 162, 764 + at / 4 * 166, 116)
        }
    }
}

/// The control at this place. The smaller ones lie on cards that are controls themselves.
pub fn control(x: i32, y: i32) -> Option<Control> {
    use Control::*;
    let single = [
        Settings, Edit, More, Wifi, Network, Data, Airplane, Previous, Play, Next, Music, Vibrate,
        Mute, Disturb, Volume, Brightness,
    ];
    let tiles = TILES.iter().map(|t| t.0);
    single
        .into_iter()
        .chain(tiles)
        .find(|c| area(*c).contains(x, y))
}

/// The part of a card's right end that takes it away.
pub fn cross() -> u32 {
    sized(96)
}

/// Where the notifications are listed. Those that do not fit are reached by scrolling.
pub fn list() -> Rect {
    let top = sized(1044);
    let height = panel_size().1.saturating_sub(top + sized(12));
    Rect::new(across(36), top, sized(648), height)
}

/// How far a list of this many notifications scrolls.
pub fn furthest(count: usize) -> u32 {
    let step = notices::card_step();
    let gap = step - notices::card_height();
    let all = (count as u32 * step).saturating_sub(gap);
    all.saturating_sub(list().height)
}

/// The notification at this place, in a list of `count` scrolled by `scroll`, and whether the
/// place is on its cross.
pub fn notice_at(count: usize, scroll: u32, x: i32, y: i32) -> Option<(usize, bool)> {
    let list = list();
    if !list.contains(x, y) {
        return None;
    }
    let down = y as u32 - list.y + scroll;
    let at = (down / notices::card_step()) as usize;
    let on_card = down % notices::card_step() < notices::card_height();
    let crossed = x >= (list.x + list.width - cross()) as i32;
    (on_card && at < count).then_some((at, crossed))
}

/// The list, scrolled by `scroll`.
fn notifications(
    canvas: &mut Canvas,
    fonts: &Fonts,
    theme: &Theme,
    shown: &[Notification],
    scroll: u32,
) {
    let list = list();
    let (step, height) = (notices::card_step(), notices::card_height());
    let end = list.y + list.height;
    // Drawn on a copy, of which only the list's rows are taken, so that cards partly out of
    // the list are cut off at its edges.
    let mut under = canvas.clone();
    for (at, notice) in shown.iter().enumerate() {
        let top = (list.y + at as u32 * step).saturating_sub(scroll);
        if top + height <= list.y || top >= end {
            continue;
        }
        let area = Rect::new(list.x, top, list.width, height);
        notices::card(&mut under, fonts, theme, area, cross(), notice);
        let x = area.x + area.width - cross() / 2;
        let (y, ink) = (area.y + sized(44), theme.muted);
        centred(
            &mut under,
            &fonts.regular,
            "\u{d7}",
            x,
            y,
            sizedf(36.0),
            ink,
        );
    }
    canvas.blit(&under, 0, 0, list.y, end);
}

/// An alarm clock, `sized(26)` across, about a point.
fn alarm_icon(canvas: &mut Canvas, theme: &Theme, (x, y): (u32, u32)) {
    canvas.circle(x, y, sized(11), theme.text);
    canvas.circle(x, y, sized(8), theme.top);
    canvas.fill(
        Rect::new(x - sized(1), y - sized(6), sized(3), sized(8)),
        theme.text,
    );
    canvas.fill(
        Rect::new(x - sized(1), y - sized(1), sized(6), sized(3)),
        theme.text,
    );
    for bell in [x - sized(9), x + sized(9)] {
        canvas.circle(bell, y - sized(10), sized(3), theme.text);
    }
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

/// What the status bar shows of the network.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Link {
    /// Joined, with a signal reaching this many of three arcs, and with an address or not.
    Wifi(u8, bool),
    Wired,
    /// There is only a wire, and it has no address.
    Unplugged,
    /// Wi-Fi is off or has joined nothing, which is shown by showing nothing.
    None,
}

fn link(status: &Status) -> Link {
    let online = status.address.is_some();
    if status.wifi.is_some() {
        let reach = network::reach(status.signal);
        Link::Wifi(reach, online)
    } else if online {
        Link::Wired
    } else if status.radio.is_some() || status.modes.airplane || status.modes.wired == Some(false) {
        Link::None
    } else {
        Link::Unplugged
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
    let mut after = sized(48) + fonts.semibold.width(&status.time, sizedf(24.0));
    for waiting in status.waiting.iter().take(ICONS) {
        let side = sized(30);
        let icon = Rect::new(after, (status_height() - side) / 2, side, side);
        let symbol = AppIcon::of(&waiting.id, &waiting.icon);
        canvas.app_icon(fonts, theme, symbol, &waiting.name, icon);
        after += sized(40);
    }
    if status.waiting.len() > ICONS {
        canvas.circle(
            after + sized(6),
            status_height() / 2,
            sized(5),
            theme.accent,
        );
    }
    if let Some(battery) = status.battery {
        battery_level(canvas, fonts, theme, battery, screen_size().0 - sized(24));
    }
    // Left of the battery, where there is one.
    let from_right = if status.battery.is_some() { 180 } else { 58 };
    let x = screen_size().0 - sized(from_right);
    let link = link(status);
    let warned = matches!(link, Link::Wifi(_, false) | Link::Unplugged);
    let colour = if warned { theme.muted } else { theme.text };
    match link {
        Link::Wifi(reach, _) => {
            let (width, height) = canvas.size();
            let mut ink = Ink::new(width, height);
            let centre = (x + sized(13), down() + sized(22));
            quick::signal(canvas, &mut ink, centre, sized(36), reach, colour);
        }
        Link::Wired | Link::Unplugged => network_icon(canvas, x, down() + sized(9), colour),
        Link::None => {}
    }
    if status.modes.airplane {
        // In the link's place, or beside it if Wi-Fi was switched on again.
        let left = if link == Link::None { 0 } else { sized(46) };
        let (width, height) = canvas.size();
        let mut ink = Ink::new(width, height);
        let centre = (x + sized(13) - left, down() + sized(22));
        Symbol::Airplane.draw(canvas, &mut ink, centre, sized(32), theme.text);
    }
    if status.alarm {
        // Left of what the network shows.
        let taken = u32::from(link != Link::None) + u32::from(status.modes.airplane);
        let centre = x + sized(13) - taken * sized(46);
        alarm_icon(canvas, theme, (centre, down() + sized(23)));
    }
    if warned {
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

/// Whether there is something to go on with: a sound that has ended, as an alarm, is not one.
pub fn unfinished(playback: &Playback) -> bool {
    let left = playback.playing || playback.position_ms < playback.duration_ms;
    !playback.title.is_empty() && left
}

/// The wallpaper behind the panel. Slow to draw, so kept until the theme changes.
pub fn backdrop(theme: &Theme) -> Canvas {
    let mut canvas = Canvas::new(panel_size().0, panel_size().1);
    quick::backdrop(&mut canvas, theme);
    canvas
}

/// Text from a place on a screen 720 wide.
fn write(
    canvas: &mut Canvas,
    font: &rd_ui::Font,
    text: &str,
    (x, y): (u32, u32),
    size: f32,
    rgb: u32,
) {
    canvas.text(font, text, across(x), sized(y), sizedf(size), rgb);
}

/// What the network's card says: the kind, and which or how it is.
fn described(status: &Status) -> (&str, &str) {
    match (&status.wifi, &status.address, status.radio) {
        (Some(wifi), _, _) => ("Wi-Fi", wifi),
        (None, Some(address), _) => ("Ethernet", address),
        (None, None, Some(true)) => ("Wi-Fi", "Not connected"),
        _ if status.modes.airplane => ("Network", "Airplane mode"),
        (None, None, Some(false)) => ("Wi-Fi", "Off"),
        _ if status.modes.wired == Some(false) => ("Ethernet", "Off"),
        _ => ("Network", "Not connected"),
    }
}

/// The network and the music, each a card with round buttons on it.
fn cards(canvas: &mut Canvas, fonts: &Fonts, ink: &mut Ink, theme: &Theme, status: &Status) {
    quick::card(canvas, theme, connections());
    quick::disc(
        canvas,
        ink,
        theme,
        area(Control::Wifi),
        Symbol::Wifi,
        status.radio == Some(true),
    );
    let (name, detail) = described(status);
    write(canvas, &fonts.semibold, name, (172, 202), 28.0, theme.text);
    let detail: String = detail.chars().take(13).collect();
    write(
        canvas,
        &fonts.regular,
        &detail,
        (172, 242),
        20.0,
        theme.muted,
    );
    canvas.round(part(64, 297, 256, 3), sizedf(1.5), theme.text, 40);
    quick::disc(
        canvas,
        ink,
        theme,
        area(Control::Data),
        Symbol::Data,
        status.modes.wired_on(),
    );
    quick::disc(
        canvas,
        ink,
        theme,
        area(Control::Airplane),
        Symbol::Airplane,
        status.modes.airplane,
    );

    quick::card(canvas, theme, music());
    canvas.round(part(396, 186, 88, 88), sizedf(20.0), theme.text, 30);
    Symbol::Note.draw(
        canvas,
        ink,
        (across(440), sized(230)),
        sized(52),
        theme.text,
    );
    let loaded = status.playback.as_ref().filter(|p| unfinished(p));
    let title: String = loaded
        .map_or("Not playing", |p| p.title.as_str())
        .chars()
        .take(18)
        .collect();
    write(
        canvas,
        &fonts.semibold,
        &title,
        (396, 294),
        28.0,
        theme.text,
    );
    let playing = loaded.is_some_and(|p| p.playing);
    let play = if playing { Symbol::Pause } else { Symbol::Play };
    for (control, symbol) in [
        (Control::Previous, Symbol::Previous),
        (Control::Play, play),
        (Control::Next, Symbol::Next),
    ] {
        let at = area(control);
        let centre = (at.x + at.width / 2, at.y + at.height / 2);
        symbol.draw(canvas, ink, centre, sized(56), theme.text);
    }
}

/// The size of what shows the volume as the keys change it.
pub fn loudness_size() -> (u32, u32) {
    (across(600), sized(104))
}

/// What shows the volume as the keys change it: how loud, along a bar.
pub fn loudness(canvas: &mut Canvas, fonts: &Fonts, theme: &Theme, level: u8) {
    let (width, height) = loudness_size();
    let pill = Rect::new(0, 0, width, height);
    let round = height as f32 / 2.0;
    canvas.round(pill, round, theme.bottom, 255);
    canvas.round(pill, round, theme.text, 30);
    let mut ink = Ink::new(width, height);
    Symbol::Speaker.draw(
        canvas,
        &mut ink,
        (sized(58), height / 2),
        sized(46),
        theme.text,
    );
    let room = width.saturating_sub(sized(230));
    let track = Rect::new(sized(108), height / 2 - sized(7), room, sized(14));
    canvas.round(track, sizedf(7.0), theme.text, 50);
    let filled = room * u32::from(level.min(100)) / 100;
    if filled > 0 {
        let fill = Rect::new(track.x, track.y, filled, track.height);
        canvas.round(fill, sizedf(7.0), theme.accent, 255);
    }
    let text = format!("{level}%");
    let at = (width.saturating_sub(sized(104)), height / 2 - sized(18));
    let size = sizedf(30.0);
    canvas.text(&fonts.semibold, &text, at.0, at.1, size, theme.text);
    // Nothing outside the pill: what is beneath shows round its ends.
    canvas.veil(pill, round, 0);
}

/// The ringer, "Do Not Disturb" and the two sliders.
fn sound(canvas: &mut Canvas, fonts: &Fonts, ink: &mut Ink, theme: &Theme, status: &Status) {
    quick::card(canvas, theme, part(36, 450, 312, 108));
    for (control, symbol) in [
        (Control::Vibrate, Symbol::Vibrate),
        (Control::Mute, Symbol::Mute),
    ] {
        quick::disc(canvas, ink, theme, area(control), symbol, false);
    }
    canvas.round(part(191, 482, 3, 44), sizedf(1.5), theme.text, 40);
    quick::card(canvas, theme, area(Control::Disturb));
    quick::disc(canvas, ink, theme, about(94, 630, 84), Symbol::Moon, false);
    write(
        canvas,
        &fonts.semibold,
        "Do Not",
        (154, 600),
        26.0,
        theme.text,
    );
    write(
        canvas,
        &fonts.semibold,
        "Disturb",
        (154, 634),
        26.0,
        theme.text,
    );
    let level = status.playback.as_ref().map_or(0, |p| p.volume);
    quick::slider(canvas, ink, theme, volume(), level, Symbol::Speaker);
    let brightness = area(Control::Brightness);
    let level = status.brightness;
    quick::slider(canvas, ink, theme, brightness, level, Symbol::Brightness);
}

pub fn panel(
    canvas: &mut Canvas,
    fonts: &Fonts,
    theme: &Theme,
    backdrop: &Canvas,
    status: &Status,
    (shown, scroll): (&[Notification], u32),
    message: Option<&str>,
) {
    canvas.blit(backdrop, 0, 0, 0, panel_size().1);
    let mut ink = Ink::new(panel_size().0, panel_size().1);
    let ink = &mut ink;
    write(
        canvas,
        &fonts.semibold,
        &status.time,
        (40, 36),
        72.0,
        theme.text,
    );
    write(
        canvas,
        &fonts.regular,
        &status.date,
        (40, 122),
        24.0,
        theme.muted,
    );
    for (control, symbol) in [
        (Control::Settings, Symbol::Settings),
        (Control::Edit, Symbol::Edit),
        (Control::More, Symbol::More),
    ] {
        quick::disc(canvas, ink, theme, area(control), symbol, false);
    }
    cards(canvas, fonts, ink, theme, status);
    sound(canvas, fonts, ink, theme, status);
    for (control, symbol, name) in TILES {
        let on = control == Control::Dark && !theme.is_light();
        quick::tile(canvas, fonts, ink, theme, area(control), (symbol, name), on);
    }
    notifications(canvas, fonts, theme, shown, scroll);
    if let Some(message) = message {
        quick::toast(canvas, fonts, theme, message, panel_size().1 - sized(100));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_icon_is_that_of_what_the_device_is_on() {
        let mut status = Status {
            time: String::new(),
            date: String::new(),
            address: None,
            radio: None,
            modes: network::Modes {
                airplane: false,
                wired: Some(true),
            },
            wifi: None,
            signal: 0,
            battery: None,
            playback: None,
            waiting: Vec::new(),
            alarm: false,
            brightness: 100,
        };
        assert_eq!(link(&status), Link::Unplugged);
        status.address = Some("10.0.2.15".into());
        assert_eq!(link(&status), Link::Wired);
        status.wifi = Some("Home".into());
        status.signal = -60;
        assert_eq!(link(&status), Link::Wifi(2, true));
        status.address = None;
        status.signal = -80;
        assert_eq!(link(&status), Link::Wifi(1, false));
        (status.wifi, status.radio) = (None, Some(false));
        assert_eq!(link(&status), Link::None);
        assert_eq!(described(&status), ("Wi-Fi", "Off"));
        status.modes.airplane = true;
        assert_eq!(described(&status), ("Network", "Airplane mode"));
        (status.radio, status.modes.airplane) = (None, false);
        status.modes.wired = Some(false);
        assert_eq!(link(&status), Link::None);
        assert_eq!(described(&status), ("Ethernet", "Off"));
    }

    #[test]
    fn a_long_list_scrolls_to_its_last_notification() {
        let (list, step) = (list(), notices::card_step());
        assert_eq!(furthest(0), 0);
        assert_eq!(furthest(2), 0);
        let most = furthest(5);
        assert!(most > 0);
        let (x, cross_x) = (list.x as i32 + 1, (list.x + list.width) as i32 - 1);
        let y = list.y as i32 + 1;
        assert_eq!(notice_at(5, 0, x, y), Some((0, false)));
        assert_eq!(notice_at(5, step, cross_x, y), Some((1, true)));
        let bottom = (list.y + list.height) as i32 - 1;
        assert!(notice_at(5, most, x, bottom).is_none_or(|(at, _)| at == 4));
        assert_eq!(notice_at(5, 0, x, list.y as i32 - 1), None);
    }
}
