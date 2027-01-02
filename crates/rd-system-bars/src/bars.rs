//! The bars as running windows: what they show and what touching them does.

use crate::alerts::Alerts;
use crate::chime;
use crate::recents::{self, Card, Done, Recents};
use crate::screenshot;
use crate::view::{self, Control, Spot, Status, Waiting};
use rd_buffer::Buffer;
use rd_interfaces::device::sized;
use rd_interfaces::notifications::Notification;
use rd_interfaces::window::{Event, MediaKey, Placement, bar_height, status_height};
use rd_interfaces::{
    apps, audio, config, downloads, ids, lock, network, notifications, power, time as clock, window,
};
use rd_service::{Error, connect};
use rd_ui::notices::Notices;
use rd_ui::quick;
use rd_ui::sheet::Sheet;
use rd_ui::theme::{self, Theme};
use rd_ui::{Canvas, Fonts, Window, screen_size, time};
use std::convert::Infallible;
use std::os::fd::AsFd;
use std::path::Path;
use std::time::{Duration, Instant};

/// A finger that moves no further than this has tapped.
fn slop() -> i32 {
    sized(20) as i32
}
/// Between pictures while the panel moves.
const FRAME: Duration = Duration::from_millis(16);
/// How often the network is looked at.
const LOOK: Duration = Duration::from_secs(3);
/// How long a message stays.
const MESSAGE: Duration = Duration::from_secs(2);
/// How long a finger swiping up stays still to ask for the recent applications.
const HOLD: Duration = Duration::from_millis(300);
/// How long a notification that arrives stays on screen.
const POP_UP: Duration = Duration::from_secs(5);
/// How long the volume shows after a key has changed it.
const LOUDNESS: Duration = Duration::from_secs(2);
/// How far a press of a volume key goes, in percent.
const STEP: u8 = 10;

fn address() -> Option<String> {
    let found = connect(network::NAME)
        .and_then(|mut n| Ok(n.invoke::<network::Interfaces>(&())?))
        .ok()?;
    found.into_iter().find_map(|i| i.address)
}

/// `None` if the device has no Wi-Fi.
fn wifi() -> Option<network::Wifi> {
    connect(network::NAME)
        .and_then(|mut n| Ok(n.invoke::<network::Status>(&())?))
        .ok()?
}

/// Airplane mode off and no wired network, if it cannot be told.
fn modes() -> network::Modes {
    let found = connect(network::NAME).and_then(|mut n| Ok(n.invoke::<network::ReadModes>(&())?));
    found.unwrap_or(network::Modes {
        airplane: false,
        wired: None,
    })
}

/// The Wi-Fi network joined, and its signal. One not in the last look counts as strong.
fn joined(wifi: Option<&network::Wifi>) -> (Option<String>, i32) {
    let name = wifi.and_then(|w| w.connected.clone());
    let mut networks = wifi.into_iter().flat_map(|w| &w.networks);
    let found = networks.find(|n| Some(&n.ssid) == name.as_ref());
    (name, found.map_or(0, |n| n.signal))
}

/// The application on screen.
fn current() -> Option<String> {
    connect(apps::NAME)
        .and_then(|mut a| Ok(a.invoke::<apps::Current>(&())?))
        .ok()?
}

/// The compositor's picture of the application of this user, at this size.
fn picture(
    compositor: &mut rd_service::Client,
    uid: u32,
    (width, height): (u32, u32),
) -> Option<Canvas> {
    let buffer = Buffer::new(width, height).ok()?;
    let drawn = compositor
        .invoke_with_files::<window::Snapshot>(&(uid, width, height), &[buffer.as_fd()])
        .ok()?;
    Canvas::from_pixels(width, height, drawn.then(|| buffer.read().ok())??)
}

fn battery() -> Option<power::Battery> {
    connect(power::NAME)
        .and_then(|mut p| Ok(p.invoke::<power::Status>(&())?))
        .ok()?
}

fn playback() -> Option<audio::Playback> {
    connect(audio::NAME)
        .and_then(|mut a| Ok(a.invoke::<audio::Status>(&())?))
        .ok()
}

/// How bright the screen was last left.
fn brightness() -> u8 {
    let kept = connect(config::NAME)
        .and_then(|mut c| Ok(c.invoke::<config::Get>(&config::BRIGHTNESS.into())?))
        .ok()
        .flatten();
    kept.and_then(|level| level.parse().ok()).unwrap_or(100)
}

fn set_brightness(level: u8) -> Result<(), Error> {
    connect(window::NAME)?.invoke::<window::SetBrightness>(&level)?;
    Ok(())
}

fn alarm_set() -> bool {
    let next = connect(clock::NAME).and_then(|mut t| Ok(t.invoke::<clock::Next>(&())?));
    next.ok().flatten().is_some()
}

/// The applications these notifications are from, each once, in their order.
fn waiting(list: &[notifications::Notification]) -> Vec<Waiting> {
    if list.is_empty() {
        return Vec::new();
    }
    let installed = connect(apps::NAME)
        .and_then(|mut a| Ok(a.invoke::<apps::List>(&())?))
        .unwrap_or_default();
    let mut found: Vec<Waiting> = Vec::new();
    for notice in list {
        if found.iter().all(|w| w.id != notice.app) {
            let app = installed.iter().find(|app| app.id == notice.app);
            found.push(Waiting {
                id: notice.app.clone(),
                name: notice.name.clone(),
                icon: app.map(|app| app.icon.clone()).unwrap_or_default(),
            });
        }
    }
    found
}

/// Whether a switch kept in the configuration is on.
fn kept_on(key: &str) -> bool {
    let kept = connect(config::NAME).and_then(|mut c| Ok(c.invoke::<config::Get>(&key.into())?));
    kept.ok().flatten().is_some_and(|value| value == "on")
}

fn keep_on(key: &str, on: bool) -> Result<(), Error> {
    let value = if on { "on" } else { "" };
    connect(config::NAME)?.invoke::<config::Set>(&(key.into(), value.into()))?;
    Ok(())
}

/// Plays the sound of a notification, under or over whatever else is playing.
fn sound() -> Result<(), Box<dyn std::error::Error>> {
    let file = chime::file();
    let buffer = Buffer::new(file.len() as u32 / 4, 1)?;
    buffer.write(&file)?;
    let play = (String::from("Notification"), audio::Over::Lower);
    connect(audio::NAME)?.invoke_with_files::<audio::PlayOver>(&play, &[buffer.as_fd()])?;
    println!("[BAR] notification sound");
    Ok(())
}

/// A notification that has just arrived, on screen for a while.
struct PopUp {
    window: Window,
    notice: notifications::Notification,
    since: Instant,
}

struct Bars {
    alerts: Alerts,
    pop_up: Option<PopUp>,
    fonts: Fonts,
    theme: Theme,
    offset: i32,
    status: Status,
    looked: Instant,
    top: Window,
    bottom: Window,
    panel: Option<(Window, Sheet)>,
    /// The volume, showing since a key changed it.
    loudness: Option<(Window, Instant)>,
    /// Where the finger now down began.
    from: i32,
    pressed: bool,
    /// The slider the finger now down is on.
    sliding: Option<Control>,
    /// How far the list of notifications is scrolled.
    scroll: u32,
    /// How far it was when the finger now down began to scroll it.
    scrolling: Option<u32>,
    backdrop: Canvas,
    /// What the panel says in passing, and when it was put up.
    message: Option<(&'static str, Instant)>,
    /// What the panel was last drawn from, so that it is drawn again only when that changes.
    drawn: Option<(
        Status,
        Vec<notifications::Notification>,
        u32,
        Option<&'static str>,
    )>,
    notices: Notices,
    /// Where a finger swiping up from the Home bar last came to, and since when it has stayed.
    rested: (i32, Instant),
    /// Whether the application on screen has been lifted by a finger on the Home bar.
    lifting: bool,
    /// The overview of recent applications, while it is up.
    recents: Option<(Window, Recents)>,
}

fn open(x: u32, y: u32, width: u32, height: u32) -> Result<Window, Error> {
    Window::open(Placement {
        x,
        y,
        width,
        height,
    })
}

impl Bars {
    fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let offset = time::offset();
        let (now, date) = time::now(offset);
        let theme = theme::current()?;
        let radio = wifi();
        let (joined, signal) = joined(radio.as_ref());
        let brightness = brightness();
        set_brightness(brightness)?;
        Ok(Self {
            alerts: Alerts::default(),
            pop_up: None,
            fonts: Fonts::load()?,
            backdrop: view::backdrop(&theme),
            theme,
            sliding: None,
            scroll: 0,
            scrolling: None,
            message: None,
            drawn: None,
            offset,
            status: Status {
                time: now,
                date,
                address: address(),
                radio: radio.as_ref().map(|r| r.enabled),
                modes: modes(),
                wifi: joined,
                signal,
                battery: battery(),
                playback: None,
                waiting: Vec::new(),
                alarm: alarm_set(),
                brightness,
                muted: kept_on(config::MUTED),
                quiet: kept_on(config::DO_NOT_DISTURB),
            },
            looked: Instant::now(),
            top: open(0, 0, screen_size().0, status_height())?,
            bottom: open(
                0,
                screen_size().1 - bar_height(),
                screen_size().0,
                bar_height(),
            )?,
            panel: None,
            loudness: None,
            from: 0,
            pressed: false,
            notices: Notices::default(),
            recents: None,
            lifting: false,
            rested: (0, Instant::now()),
        })
    }

    /// Only what differs from what is shown is sent.
    fn draw(&mut self) -> Result<(), Error> {
        let mut canvas = Canvas::new(screen_size().0, status_height());
        view::status(&mut canvas, &self.fonts, &self.theme, &self.status);
        self.top.show(&canvas)?;
        let mut canvas = Canvas::new(screen_size().0, bar_height());
        view::home_bar(&mut canvas, &self.theme, self.pressed);
        self.bottom.show(&canvas)?;
        if self.panel.is_some() {
            self.draw_panel()?;
        }
        Ok(())
    }

    /// Draws the panel if anything on it has changed.
    fn draw_panel(&mut self) -> Result<(), Error> {
        let mut status = self.status.clone();
        // How far a song has got is not shown, only whether there is more of it.
        if let Some(playback) = &mut status.playback {
            playback.position_ms = u64::from(!view::unfinished(playback));
            playback.duration_ms = 1;
        }
        let message = self
            .message
            .filter(|(_, put)| put.elapsed() < MESSAGE)
            .map(|(text, _)| text);
        self.scroll = self.scroll.min(view::furthest(&self.notices.list));
        let now = (status, self.notices.list.clone(), self.scroll, message);
        if self.drawn.as_ref() == Some(&now) {
            return Ok(());
        }
        let Some((panel, _)) = &mut self.panel else {
            return Ok(());
        };
        let mut canvas = Canvas::new(view::panel_size().0, view::panel_size().1);
        let (fonts, theme) = (&self.fonts, &self.theme);
        let list = &self.notices.list;
        view::panel(
            &mut canvas,
            fonts,
            theme,
            &self.backdrop,
            &self.status,
            (list, self.scroll),
            message,
        );
        panel.show(&canvas)?;
        self.drawn = Some(now);
        Ok(())
    }

    /// Makes the panel, out of sight above the screen, for a finger to pull down.
    fn raise_panel(&mut self) -> Result<(), Error> {
        let mut window = open(0, 0, view::panel_size().0, view::panel_size().1)?;
        window.shift(-(view::panel_size().1 as i32))?;
        self.status.playback = playback();
        self.panel = Some((window, Sheet::new(view::panel_size().1 as f32)));
        self.drawn = None;
        self.message = None;
        self.scroll = 0;
        self.scrolling = None;
        // It is on the panel too.
        self.put_pop_up_away()?;
        self.draw()
    }

    fn close_panel(&mut self) {
        if let Some((_, sheet)) = &mut self.panel {
            sheet.settle(false);
        }
    }

    /// Moves the panel to where it now is, and takes it away once it is out of sight.
    fn slide(&mut self) -> Result<(), Error> {
        let Some((window, sheet)) = &mut self.panel else {
            return Ok(());
        };
        if let Some(down) = sheet.step() {
            window.shift(down - view::panel_size().1 as i32)?;
            if sheet.arrived() {
                let state = if down == 0 { "closed" } else { "opened" };
                println!("[BAR] panel {state}");
            }
        }
        if sheet.gone()
            && let Some((window, _)) = self.panel.take()
        {
            window.close()?;
        }
        Ok(())
    }

    /// Sets what a slider is of, the volume or the brightness, to what the finger at `y` asks.
    fn slide_to(&mut self, control: Control, y: i32) -> Result<(), Error> {
        let level = quick::level(view::area(control), y);
        if control == Control::Brightness {
            set_brightness(level)?;
            self.status.brightness = level;
            return Ok(());
        }
        connect(audio::NAME)?.invoke::<audio::SetVolume>(&level)?;
        if let Some(playback) = &mut self.status.playback {
            playback.volume = level;
        }
        Ok(())
    }

    /// The finger has left a slider. The brightness is kept for the next start.
    fn let_go(&mut self, control: Control, y: i32) -> Result<(), Error> {
        let level = quick::level(view::area(control), y);
        if control == Control::Brightness {
            let kept = (config::BRIGHTNESS.into(), level.to_string());
            connect(config::NAME)?.invoke::<config::Set>(&kept)?;
            println!("[BAR] brightness = {level}");
        } else {
            println!("[BAR] volume = {level}");
        }
        Ok(())
    }

    /// A volume key: the volume goes a step, and shows for a while unless the panel, which
    /// has a slider of its own, is down.
    fn take_screenshot(&mut self) {
        let taken = connect(window::NAME)
            .and_then(|mut compositor| screenshot::take(&mut compositor, screen_size()));
        match taken {
            Ok(path) => {
                println!("[BAR] screenshot {}", path.display());
                self.say("Screenshot saved");
                if let Err(error) = self.show_taken(&path) {
                    println!("[BAR] cannot say so: {error}");
                }
            }
            Err(error) => {
                println!("[BAR] cannot take a screenshot: {error}");
                self.say("Screenshot failed");
            }
        }
    }

    /// Says so over whatever is on screen, as a notification pops up; a tap opens Files. With
    /// the panel down, the panel says it.
    fn show_taken(&mut self, path: &Path) -> Result<(), Error> {
        if self.panel.is_some() {
            return Ok(());
        }
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        self.show_pop_up(Notification {
            app: "com.rustdroid.files".into(),
            name: "Screenshot".into(),
            uid: 0,
            id: 0,
            title: "Screenshot saved".into(),
            text: name.into_owned(),
            ongoing: false,
            progress: None,
            actions: Vec::new(),
        })
    }

    fn step_volume(&mut self, up: bool) -> Result<(), Error> {
        let Some(mut now) = playback() else {
            return Ok(());
        };
        now.volume = if up {
            now.volume.saturating_add(STEP).min(100)
        } else {
            now.volume.saturating_sub(STEP)
        };
        connect(audio::NAME)?.invoke::<audio::SetVolume>(&now.volume)?;
        println!("[BAR] volume = {}", now.volume);
        let level = now.volume;
        self.status.playback = Some(now);
        if self.panel.is_some() {
            return Ok(());
        }
        let (width, height) = view::loudness_size();
        let mut window = match self.loudness.take() {
            Some((window, _)) => window,
            None => {
                let x = (screen_size().0 - width) / 2;
                open(x, status_height() + sized(16), width, height)?
            }
        };
        let mut canvas = Canvas::new(width, height);
        view::loudness(&mut canvas, &self.fonts, &self.theme, level);
        window.show(&canvas)?;
        self.loudness = Some((window, Instant::now()));
        Ok(())
    }

    /// Takes the volume away once it has shown long enough.
    fn put_volume_away(&mut self) -> Result<(), Error> {
        let done = |(_, since): &mut (Window, Instant)| since.elapsed() >= LOUDNESS;
        if let Some((window, _)) = self.loudness.take_if(done) {
            window.close()?;
        }
        Ok(())
    }

    /// Pauses what is playing, or goes on with it.
    fn play_or_pause(&mut self) -> Result<(), Error> {
        let Some(now) = playback().filter(view::unfinished) else {
            return Ok(());
        };
        connect(audio::NAME)?.invoke::<audio::Pause>(&now.playing)?;
        println!(
            "[BAR] music {}",
            if now.playing { "paused" } else { "playing" }
        );
        self.status.playback = playback();
        Ok(())
    }

    /// Goes on to the next queued, or back.
    fn skip(&mut self, forward: bool) -> Result<(), Error> {
        connect(audio::NAME)?.invoke::<audio::Skip>(&forward)?;
        println!(
            "[BAR] music skipped {}",
            if forward { "on" } else { "back" }
        );
        self.status.playback = playback();
        Ok(())
    }

    fn say(&mut self, message: &'static str) {
        self.message = Some((message, Instant::now()));
    }

    /// Looks at the network again.
    fn look_at_network(&mut self) {
        self.status.address = address();
        self.status.modes = modes();
        let radio = wifi();
        self.status.radio = radio.as_ref().map(|r| r.enabled);
        (self.status.wifi, self.status.signal) = joined(radio.as_ref());
    }

    /// A tap on one of the network's buttons.
    fn switch(&mut self, control: Control) -> Result<(), Error> {
        let modes = self.status.modes;
        match control {
            Control::Wifi => match self.status.radio {
                Some(on) => connect(network::NAME)?.invoke::<network::Enable>(&!on)?,
                None => self.say("No Wi-Fi"),
            },
            Control::Data => match modes.wired {
                Some(_) if modes.airplane => self.say("Airplane mode is on"),
                Some(on) => connect(network::NAME)?.invoke::<network::EnableWired>(&!on)?,
                None => self.say("No mobile network"),
            },
            _ => connect(network::NAME)?.invoke::<network::SetAirplane>(&!modes.airplane)?,
        }
        self.look_at_network();
        Ok(())
    }

    /// Puts the panel away and shows an application.
    fn open_app(&mut self, id: &str) -> Result<(), Error> {
        self.close_panel();
        connect(apps::NAME)?.invoke::<apps::Open>(&id.into())?;
        Ok(())
    }

    /// A tap on the panel.
    fn choose(&mut self, x: i32, y: i32) -> Result<(), Box<dyn std::error::Error>> {
        let Some(control) = view::control(x, y) else {
            return self.choose_notice(x, y);
        };
        match control {
            Control::Wifi | Control::Data | Control::Airplane => self.switch(control)?,
            Control::Settings | Control::Network => {
                self.open_app(apps::SETTINGS)?;
            }
            Control::Music => self.open_app("com.rustdroid.music")?,
            Control::Calculator => self.open_app("com.rustdroid.calculator")?,
            Control::Play => self.play_or_pause()?,
            Control::Previous => self.skip(false)?,
            Control::Next => self.skip(true)?,
            Control::Dark => theme::choose(self.theme.with_light(!self.theme.is_light()))?,
            Control::Lock => {
                connect(lock::NAME)?.invoke::<lock::Lock>(&())?;
                self.close_panel();
            }
            Control::Mute => {
                self.status.muted = !self.status.muted;
                keep_on(config::MUTED, self.status.muted)?;
                println!("[BAR] muted = {}", self.status.muted);
            }
            Control::Disturb => {
                self.status.quiet = !self.status.quiet;
                keep_on(config::DO_NOT_DISTURB, self.status.quiet)?;
                println!("[BAR] do not disturb = {}", self.status.quiet);
                self.say(if self.status.quiet {
                    "Do not disturb is on"
                } else {
                    "Do not disturb is off"
                });
            }
            // Followed as the finger moves.
            Control::Volume | Control::Brightness => {}
            // Shown, but with nothing behind them yet; docs/ROADMAP.md lists them.
            Control::Edit
            | Control::More
            | Control::Vibrate
            | Control::Bluetooth
            | Control::Rotate
            | Control::Flashlight
            | Control::Location
            | Control::Hotspot => {
                println!("[BAR] not yet: {control:?}");
                self.say("Work in progress");
            }
        }
        Ok(())
    }

    /// Takes the application off the screen and shows those used lately.
    fn show_recents(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        self.close_panel();
        connect(apps::NAME)?.invoke::<apps::Home>(&())?;
        let found = connect(apps::NAME)?.invoke::<apps::Recent>(&())?;
        let mut pictures = connect(window::NAME)?;
        let (width, height) = recents::card_size();
        let cards = found.into_iter().map(|recent| {
            let picture = (recent.uid != 0)
                .then(|| picture(&mut pictures, recent.uid, (width, height)))
                .flatten();
            Card {
                id: recent.app.id,
                name: recent.app.name,
                icon: recent.app.icon,
                picture,
            }
        });
        let overview = Recents::new(cards.collect());
        println!("[RECENTS] shown {}", overview.cards.len());
        if self.recents.is_none() {
            let (width, height) = recents::area();
            self.recents = Some((open(0, status_height(), width, height)?, overview));
        }
        self.draw_recents()?;
        Ok(())
    }

    fn draw_recents(&mut self) -> Result<(), Error> {
        let Some((window, overview)) = &mut self.recents else {
            return Ok(());
        };
        let (width, height) = recents::area();
        let mut canvas = Canvas::new(width, height);
        overview.draw(&mut canvas, &self.fonts, &self.theme, &self.backdrop);
        window.show(&canvas)
    }

    fn close_recents(&mut self) -> Result<(), Error> {
        if let Some((window, _)) = self.recents.take() {
            window.close()?;
            println!("[RECENTS] closed");
        }
        Ok(())
    }

    /// What a finger lifted from the overview has asked for.
    fn recents_done(&mut self, done: Done) -> Result<(), Box<dyn std::error::Error>> {
        match done {
            Done::Nothing => self.draw_recents()?,
            Done::Leave => self.close_recents()?,
            Done::Open(id) => {
                connect(apps::NAME)?.invoke::<apps::Open>(&id)?;
                self.close_recents()?;
            }
            Done::Remove(id) => {
                connect(apps::NAME)?.invoke::<apps::Forget>(&id)?;
                println!("[RECENTS] removed {id}");
                self.draw_recents()?;
            }
            Done::Clear => {
                let all = self.recents.as_ref().map_or_else(Vec::new, |(_, o)| {
                    o.cards.iter().map(|card| card.id.clone()).collect()
                });
                for id in all {
                    connect(apps::NAME)?.invoke::<apps::Forget>(&id)?;
                }
                println!("[RECENTS] cleared");
                self.close_recents()?;
            }
        }
        Ok(())
    }

    /// A tap on a notification in the panel.
    fn choose_notice(&mut self, x: i32, y: i32) -> Result<(), Box<dyn std::error::Error>> {
        let list = &self.notices.list;
        let Some((at, spot)) = view::notice_at(list, self.scroll, x, y) else {
            return Ok(());
        };
        let notice = list[at].clone();
        self.use_notice(&notice, spot)
    }

    /// Opens its application, presses one of its buttons, or on its cross only takes it away.
    fn use_notice(
        &mut self,
        notice: &notifications::Notification,
        spot: Spot,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let (uid, id) = (notice.uid, notice.id);
        if spot != Spot::Cross {
            self.close_panel();
            // Told first, so that the application finds it as it comes on screen.
            if let Spot::Button(at) = spot {
                connect(notifications::NAME)?.invoke::<notifications::Act>(&(uid, id, at))?;
                println!("[BAR] button {at} of {}", notice.app);
            }
            connect(apps::NAME)?.invoke::<apps::Open>(&notice.app)?;
        }
        match notice.ongoing {
            // Only a download is shown as going on by another than its application.
            true if uid == ids::DOWNLOADS && spot == Spot::Cross => {
                connect(downloads::NAME)?.invoke::<downloads::Cancel>(&id)?;
            }
            true => {}
            false => {
                connect(notifications::NAME)?.invoke::<notifications::Dismiss>(&(uid, id))?;
            }
        }
        Ok(())
    }

    /// Sounds and shows a notification that has just arrived, unless the user has asked not
    /// to be, or its application is on screen to say it itself.
    fn announce(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let Some(new) = self.alerts.arrived(&self.notices.list, Instant::now()) else {
            return Ok(());
        };
        if self.status.quiet {
            return Ok(());
        }
        let notice = new.clone();
        if !self.status.muted
            && let Err(error) = sound()
        {
            println!("[BAR] no sound: {error}");
        }
        if self.panel.is_some() || current().as_ref() == Some(&notice.app) {
            return Ok(());
        }
        self.show_pop_up(notice)?;
        Ok(())
    }

    fn show_pop_up(&mut self, notice: Notification) -> Result<(), Error> {
        self.put_pop_up_away()?;
        let area = view::pop_up(&notice);
        let mut window = open(area.x, area.y, area.width, area.height)?;
        let mut canvas = Canvas::new(area.width, area.height);
        view::popped(&mut canvas, &self.fonts, &self.theme, &notice);
        window.show(&canvas)?;
        println!("[BAR] popped up: {}", notice.app);
        self.pop_up = Some(PopUp {
            window,
            notice,
            since: Instant::now(),
        });
        Ok(())
    }

    fn put_pop_up_away(&mut self) -> Result<(), Error> {
        if let Some(pop_up) = self.pop_up.take() {
            pop_up.window.close()?;
        }
        Ok(())
    }

    /// A finger lifted from the pop-up: a swipe up puts it away, a tap uses it.
    fn pop_up_released(&mut self, x: i32, y: i32) -> Result<(), Box<dyn std::error::Error>> {
        let Some(pop_up) = &self.pop_up else {
            return Ok(());
        };
        let notice = pop_up.notice.clone();
        if self.from - y > slop() {
            println!("[BAR] pop-up put away");
        } else {
            // It has no cross: a tap anywhere but a button opens.
            let area = view::pop_up(&notice);
            let within = rd_ui::Rect::new(0, 0, area.width, area.height);
            let spot = match view::spot(&notice, within, x, y) {
                Spot::Cross => Spot::Body,
                spot => spot,
            };
            self.use_notice(&notice, spot)?;
        }
        self.put_pop_up_away()?;
        Ok(())
    }

    fn handle(&mut self, event: Event) -> Result<(), Box<dyn std::error::Error>> {
        match event {
            Event::Button {
                surface,
                x,
                y,
                pressed,
            } if self
                .pop_up
                .as_ref()
                .is_some_and(|p| p.window.id() == surface) =>
            {
                if pressed {
                    self.from = y;
                } else {
                    self.pop_up_released(x, y)?;
                }
            }
            Event::Screenshot { .. } => self.take_screenshot(),
            Event::Volume { up, .. } => self.step_volume(up)?,
            Event::Media { key, .. } => match key {
                MediaKey::PlayPause => self.play_or_pause()?,
                MediaKey::Next => self.skip(true)?,
                MediaKey::Previous => self.skip(false)?,
            },
            Event::Restyle { .. } => {
                self.theme = theme::current()?;
                self.backdrop = view::backdrop(&self.theme);
                self.drawn = None;
                self.offset = time::offset();
            }
            Event::Button {
                surface,
                x,
                y,
                pressed,
            } => {
                if pressed {
                    self.from = y;
                    self.rested = (y, Instant::now());
                }
                if surface == self.bottom.id() {
                    self.pressed = pressed;
                    if !pressed {
                        // Swiped up and held there, it asks for those used lately. A tap or a
                        // quick swipe goes home.
                        let up = self.from - y > bar_height() as i32;
                        if up && self.rested.1.elapsed() >= HOLD {
                            self.show_recents()?;
                        } else {
                            self.close_recents()?;
                            self.close_panel();
                            connect(apps::NAME)?.invoke::<apps::Home>(&())?;
                        }
                        // After going home, which shrinks it away from where the finger had it.
                        if std::mem::take(&mut self.lifting) {
                            connect(window::NAME)?.invoke::<window::Lift>(&0)?;
                        }
                    }
                } else if let Some((window, overview)) = &mut self.recents
                    && window.id() == surface
                {
                    if pressed {
                        overview.press((x, y));
                    } else {
                        let done = overview.release((x, y));
                        self.recents_done(done)?;
                    }
                } else if surface == self.top.id() {
                    if pressed && self.panel.is_none() {
                        self.raise_panel()?;
                    }
                    if let Some((_, sheet)) = &mut self.panel {
                        if pressed {
                            sheet.hold(y);
                        } else {
                            sheet.release();
                        }
                    }
                } else if let Some((window, sheet)) = &mut self.panel
                    && window.id() == surface
                {
                    let slider = [Control::Volume, Control::Brightness]
                        .into_iter()
                        .find(|&control| view::area(control).contains(x, y));
                    let scrolls =
                        view::furthest(&self.notices.list) > 0 && view::list().contains(x, y);
                    if pressed && let Some(control) = slider {
                        self.sliding = Some(control);
                        self.slide_to(control, y)?;
                    } else if let Some(control) = self.sliding.take() {
                        self.let_go(control, y)?;
                    } else if pressed && scrolls {
                        // The finger moves the list, and the panel stays.
                        self.scrolling = Some(self.scroll);
                    } else if pressed {
                        sheet.hold(y);
                    } else {
                        let tapped = (y - self.from).abs() <= slop();
                        if self.scrolling.take().is_none() {
                            sheet.release();
                        } else if !tapped {
                            println!("[BAR] notifications scrolled");
                        }
                        if tapped {
                            self.choose(x, y)?;
                        }
                    }
                }
            }
            Event::Motion { surface, x, y } => {
                if surface == self.bottom.id() && (y - self.rested.0).abs() > slop() {
                    self.rested = (y, Instant::now());
                }
                let up = (self.from - y).max(0);
                if surface == self.bottom.id() && self.pressed && (self.lifting || up > slop()) {
                    self.lifting = true;
                    connect(window::NAME)?.invoke::<window::Lift>(&(up as u32))?;
                }
                if let Some((window, overview)) = &mut self.recents
                    && window.id() == surface
                {
                    overview.drag((x, y));
                    self.draw_recents()?;
                } else if let Some(control) = self.sliding {
                    self.slide_to(control, y)?;
                } else if let Some(began) = self.scrolling {
                    let most = view::furthest(&self.notices.list) as i32;
                    self.scroll = (began as i32 + self.from - y).clamp(0, most) as u32;
                } else if let Some((_, sheet)) = &mut self.panel {
                    sheet.drag(y);
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn run(mut self) -> Result<Infallible, Box<dyn std::error::Error>> {
        self.draw()?;
        println!("[BAR] shown");
        loop {
            // Events of all the windows arrive together. Waits, up to a second, only
            // while nothing is moving.
            let moving = self.panel.as_ref().is_some_and(|(_, sheet)| sheet.moving());
            let events = if moving {
                std::thread::sleep(FRAME);
                self.bottom.poll_events()?
            } else {
                self.bottom.next_events()?
            };
            for event in events {
                self.handle(event)?;
            }
            self.slide()?;
            if self.recents.is_some() && current().is_some() {
                self.close_recents()?;
            }
            self.put_volume_away()?;
            (self.status.time, self.status.date) = time::now(self.offset);
            if self.panel.is_some() {
                self.status.playback = playback();
            }
            if self.notices.refresh() {
                self.status.waiting = waiting(&self.notices.list);
                // A failure to pop up must not take the bars down.
                if let Err(error) = self.announce() {
                    println!("[BAR] cannot announce: {error}");
                }
            }
            let stale = |p: &PopUp| {
                p.since.elapsed() >= POP_UP
                    || !self
                        .notices
                        .list
                        .iter()
                        .any(|n| (n.uid, n.id) == (p.notice.uid, p.notice.id))
            };
            if self.pop_up.as_ref().is_some_and(stale) {
                self.put_pop_up_away()?;
            }
            if self.looked.elapsed() >= LOOK {
                self.look_at_network();
                self.status.battery = battery();
                self.status.alarm = alarm_set();
                self.looked = Instant::now();
            }
            self.draw()?;
        }
    }
}

pub fn session() -> Result<Infallible, Box<dyn std::error::Error>> {
    Bars::new()?.run()
}
