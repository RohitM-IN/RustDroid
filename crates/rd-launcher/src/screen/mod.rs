//! The home screen's window: touches, typing and redrawing.

mod touch;

use rd_interfaces::config;
use rd_interfaces::window::{Event, Placement};
use rd_launcher::data::{read, tick};
use rd_launcher::layout;
use rd_launcher::menu::Menu;
use rd_launcher::motion::Motion;
use rd_launcher::ribbon::{Art, Search, listed};
use rd_service::{Error, Watch, connect};
use rd_ui::keyboard::{self, Typed};
use rd_ui::{Canvas, Fonts, Rect, Window, screen_size};
use std::convert::Infallible;
use std::time::{Duration, Instant};

/// The time between pictures of something moving.
const FRAME: Duration = Duration::from_millis(16);
/// How long the orbit takes to come to rest on returning home.
const INTRO: f32 = 0.6;
const LONGEST_QUERY: usize = 24;
/// Between askings for what seldom changes: the applications, the network and the space.
const LOOK: Duration = Duration::from_secs(10);
/// A finger resting this long on an application opens its menu.
const HOLD: Duration = Duration::from_millis(500);

fn set(key: &str, value: String) -> Result<(), Error> {
    connect(config::NAME)?.invoke::<config::Set>(&(key.into(), value))?;
    Ok(())
}

struct Screen {
    fonts: Fonts,
    art: Art,
    motion: Motion,
    search: Search,
    menu: Option<Menu>,
    /// Since when a finger has rested on an application.
    held: Option<Instant>,
    /// The finger that opened the menu has not yet lifted.
    lifting: bool,
    /// The application a finger is holding down, and the area that lights up for it, if one
    /// does.
    pressed: Option<(Option<Rect>, usize)>,
    /// Since when the orbit has been coming to rest.
    intro: Option<Instant>,
    /// No application covers it.
    visible: bool,
    clock: Instant,
}

impl Screen {
    fn now(&self) -> f32 {
        self.clock.elapsed().as_secs_f32()
    }

    fn draw(&mut self, canvas: &mut Canvas) {
        let intro = self
            .intro
            .map_or(1.0, |since| since.elapsed().as_secs_f32() / INTRO);
        if intro >= 1.0 {
            self.intro = None;
        }
        let apps = &self.art.home().apps;
        self.motion.pages = layout::pages(apps.len());
        self.motion.page = self.motion.page.min(self.motion.pages - 1);
        let keys = if self.search.typing {
            keyboard::height()
        } else {
            0
        };
        let found = listed(apps, &self.search.query).len();
        self.motion.most = layout::most_scroll(found, layout::grid_height(keys)) as f32;
        self.art.search(&self.fonts, &self.search);
        let pressed = self.pressed.and_then(|p| p.0);
        self.art
            .compose(canvas, &self.motion, intro.min(1.0), pressed);
        let theme = self.art.home().theme;
        if let Some(menu) = &self.menu {
            menu.draw(canvas, &self.fonts, theme);
        }
    }
}

/// Opens setup on a device that has not finished it. A test of something else says to skip it,
/// on the kernel's command line.
fn set_up() -> Result<(), rd_service::Error> {
    let skipped = std::fs::read_to_string("/proc/cmdline")
        .is_ok_and(|line| line.split_whitespace().any(|word| word == "rd.setup=skip"));
    let done = connect(config::NAME)?.invoke::<config::Get>(&config::SETUP_DONE.into())?;
    if skipped || done.is_some() {
        return Ok(());
    }
    let route = (config::SETTINGS_ROUTE.into(), "setup".into());
    connect(config::NAME)?.invoke::<config::Set>(&route)?;
    connect(rd_interfaces::apps::NAME)?
        .invoke::<rd_interfaces::apps::Open>(&rd_interfaces::apps::SETTINGS.into())?;
    Ok(())
}

pub fn session() -> Result<Infallible, Error> {
    let fonts = Fonts::load()?;
    let (width, height) = screen_size();
    let mut window = Window::open(Placement {
        x: 0,
        y: 0,
        width,
        height,
    })?;
    let mut canvas = Canvas::new(width, height);
    // The boot logo is up until the first picture, so that one should be complete. It needs
    // the applications; a summary that stays away is shown as unknown after a while.
    let started = Instant::now();
    let home = loop {
        let home = read()?;
        let summaries = home.online.is_some() && home.free_mib.is_some();
        if !home.apps.is_empty() && (summaries || started.elapsed() > Duration::from_secs(5)) {
            break home;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let mut screen = Screen {
        art: Art::new(&fonts, home),
        fonts,
        motion: Motion::new(),
        search: Search::default(),
        menu: None,
        held: None,
        lifting: false,
        pressed: None,
        intro: None,
        visible: true,
        clock: Instant::now(),
    };
    screen.draw(&mut canvas);
    window.show(&canvas)?;
    println!("[LAUNCHER] shown");
    if let Err(error) = set_up() {
        println!("[LAUNCHER] cannot open setup: {error}");
    }

    let mut frame = Instant::now();
    let mut was_open = false;
    let mut looked = Instant::now();
    // Settings say when they change, so are only read again then.
    let mut settings = Watch::<config::Watch>::new();
    let mut seen = settings.version();
    let mut offset = rd_ui::time::offset();
    loop {
        // A held key types as time goes by, so is waited on like something moving.
        let moving = screen.motion.animating() || screen.intro.is_some() || screen.holding();
        let events = if moving {
            std::thread::sleep(FRAME.saturating_sub(frame.elapsed()));
            window.poll_events()?
        } else {
            window.next_events()?
        };
        let seconds = if moving {
            frame.elapsed().as_secs_f32()
        } else {
            0.0
        };
        frame = Instant::now();
        screen.motion.step(seconds);
        // Idle: pick up a new minute or a changed setting. Not while covered.
        let idle = events.is_empty() && !moving && screen.visible;
        if idle {
            let version = settings.version();
            let home = if version != seen || looked.elapsed() >= LOOK {
                (seen, looked) = (version, Instant::now());
                offset = rd_ui::time::offset();
                read()?
            } else {
                let mut home = screen.art.home().clone();
                tick(&mut home, offset);
                home
            };
            if home == *screen.art.home() {
                continue;
            }
            screen.art.update(&screen.fonts, home);
        } else if events.is_empty() && !moving {
            continue;
        }
        for event in events {
            match event {
                Event::Typed {
                    typed: Typed::Copy, ..
                } => {
                    window.copy(&screen.search.query);
                }
                Event::Typed {
                    typed: Typed::Paste,
                    ..
                } => {
                    let text = window.paste().unwrap_or_default();
                    keyboard::pasted(&text, false).for_each(|typed| screen.key(typed));
                }
                event => screen.event(event)?,
            }
        }
        screen.hold();
        if screen.motion.drawer <= 0.0 && !screen.motion.touching() {
            screen.search = Search::default();
        }
        let open = screen.motion.open();
        if open && !was_open {
            println!("[LAUNCHER] drawer opened");
        }
        was_open = open;
        screen.draw(&mut canvas);
        window.show(&canvas)?;
        window.typing(screen.search.typing && open)?;
    }
}
