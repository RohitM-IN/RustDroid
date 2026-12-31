//! The picker on screen: folders to go into, and a file to choose or a place to keep one.

use crate::folders::{self, Entry, PLACES, Spot};
use crate::request::{Asked, Requests, Wanted, shown};
use rd_interfaces::window::{Event, Placement, bar_height};
use rd_sdk::design::{Art, Cache, Hit, Layout, Page, Ruler, Tone, item};
use rd_sdk::{Glyph, Screen, Theme};
use rd_ui::theme;
use rd_ui::{Canvas, Fonts, Rect, Window, screen_size};
use std::convert::Infallible;
use std::error::Error;
use std::sync::Arc;

/// How far a finger moves before it is scrolling and no longer a tap.
const DRAG: i32 = 12;

#[derive(Clone)]
enum Message {
    Cancel,
    Up,
    Place(usize),
    Enter(String),
    Choose(String),
    SaveHere,
}

/// Where the user is.
struct Browsing {
    places: Vec<usize>,
    /// None while choosing between places.
    spot: Option<Spot>,
    entries: Vec<Entry>,
    scroll: u32,
}

impl Browsing {
    fn new(asked: &Asked) -> Self {
        let places = folders::places();
        let only = (places.len() == 1).then(|| Spot {
            place: places[0],
            below: Vec::new(),
        });
        let mut browsing = Self {
            places,
            spot: None,
            entries: Vec::new(),
            scroll: 0,
        };
        browsing.go(only, asked);
        browsing
    }

    fn go(&mut self, spot: Option<Spot>, asked: &Asked) {
        let endings = match &asked.wanted {
            Wanted::Open(endings) => endings.as_slice(),
            Wanted::Save(_) => &[],
        };
        self.entries = spot.as_ref().map_or_else(Vec::new, |spot| {
            folders::list(spot, endings)
                .inspect_err(|e| println!("[PICKER] cannot list: {e}"))
                .unwrap_or_default()
        });
        self.spot = spot;
        self.scroll = 0;
    }

    /// The folder above, unless this is the top.
    fn above(&self) -> Option<Option<Spot>> {
        let mut spot = self.spot.clone()?;
        if spot.below.pop().is_some() {
            return Some(Some(spot));
        }
        (self.places.len() > 1).then_some(None)
    }

    fn page(&self, asked: &Asked) -> Page<Message> {
        let title = match (&self.spot, &asked.wanted) {
            (Some(spot), _) => match spot.below.last() {
                Some(folder) => folder.clone(),
                None => PLACES[spot.place].0.into(),
            },
            (None, Wanted::Open(_)) => "Open".into(),
            (None, Wanted::Save(_)) => "Save to".into(),
        };
        let mut page = Page::new(title).action("Cancel", Message::Cancel);
        if self.above().is_some() {
            page = page.back(Message::Up);
        }
        page = page.note(match &asked.wanted {
            Wanted::Open(_) => format!("Choose a file for {}", asked.name),
            Wanted::Save(name) => format!("Save \"{name}\" from {}", asked.name),
        });
        let Some(spot) = &self.spot else {
            return page.items(self.places.iter().map(|&place| {
                item(PLACES[place].0)
                    .art(Art::Symbol(Glyph::Files, 0x6D_5BD0))
                    .tap(Message::Place(place))
            }));
        };
        if matches!(asked.wanted, Wanted::Save(_)) {
            page = page.tool("Save here", Message::SaveHere, Tone::Usual);
        }
        if self.entries.is_empty() {
            let hint = match asked.wanted {
                Wanted::Open(_) if spot.below.is_empty() => "No files of the kind asked for",
                _ => "This folder is empty",
            };
            return page.empty("Nothing here", hint);
        }
        let opening = matches!(asked.wanted, Wanted::Open(_));
        page.items(self.entries.iter().map(move |entry| {
            let name = entry.name.clone();
            if entry.folder {
                return item(name.clone())
                    .art(Art::Symbol(Glyph::Files, 0x2F_7DD1))
                    .tap(Message::Enter(name));
            }
            let row = item(name.clone())
                .detail(size(entry.size))
                .art(Art::Tag(tag(&name), 0x4A_5568));
            if opening {
                row.tap(Message::Choose(name))
            } else {
                row.enabled(false)
            }
        }))
    }

    /// Acts on a choice. `false` once the request is finished with.
    fn act(&mut self, message: Message, asked: &Asked, requests: &Arc<Requests>) -> bool {
        match message {
            Message::Cancel => {
                requests.cancel(asked.number);
                return false;
            }
            Message::Up => {
                if let Some(above) = self.above() {
                    self.go(above, asked);
                }
            }
            Message::Place(place) => {
                println!("[PICKER] in {}", PLACES[place].0);
                let below = Vec::new();
                self.go(Some(Spot { place, below }), asked);
            }
            Message::Enter(name) => {
                if let Some(mut spot) = self.spot.clone() {
                    println!("[PICKER] in {name}");
                    spot.below.push(name);
                    self.go(Some(spot), asked);
                }
            }
            Message::Choose(name) => {
                if let Some(spot) = self.spot.clone() {
                    requests.open_file(asked.number, spot, name);
                    return false;
                }
            }
            Message::SaveHere => {
                if let (Some(spot), Wanted::Save(name)) = (self.spot.clone(), &asked.wanted) {
                    requests.save_file(asked.number, spot, name.clone());
                    return false;
                }
            }
        }
        true
    }
}

fn size(bytes: u64) -> String {
    match bytes {
        0..1024 => format!("{bytes} B"),
        1024..1_048_576 => format!("{} KB", bytes >> 10),
        _ => format!("{} MB", bytes >> 20),
    }
}

/// The ending of a file's name, short enough for the circle beside it.
fn tag(name: &str) -> String {
    let ending = name.rsplit_once('.').map_or("", |(_, ending)| ending);
    ending.chars().take(3).collect::<String>().to_uppercase()
}

/// A finger on the screen.
#[derive(Clone, Copy)]
struct Finger {
    from: (i32, i32),
    scroll: u32,
    dragging: bool,
}

/// Shows one request until it is answered, or its application leaves the screen.
fn put(fonts: &Fonts, requests: &Arc<Requests>, asked: &Asked) -> Result<(), Box<dyn Error>> {
    let (width, height) = (screen_size().0, screen_size().1 - bar_height());
    let area = Rect::new(0, 0, width, height);
    let mut canvas = Canvas::new(width, height);
    let mut cache = Cache::default();
    let look: Theme = theme::current()?;
    let ruler = Ruler {
        fonts,
        look: look.look,
    };
    let mut window = Window::open(Placement {
        x: 0,
        y: 0,
        width,
        height,
    })?;
    let mut browsing = Browsing::new(asked);
    let mut finger: Option<Finger> = None;
    let mut redraw = true;
    while requests.open(asked.number) {
        if redraw {
            let page = browsing.page(asked);
            let layout = Layout::new(&page, &ruler, area, browsing.scroll, 0);
            let pressed = finger
                .filter(|f| !f.dragging)
                .and_then(|f| layout.touched(f.from.0, f.from.1));
            let mut screen = Screen {
                canvas: &mut canvas,
                fonts,
                theme: look,
            };
            layout.draw(&mut screen, None, pressed, &mut cache);
            window.show(&canvas)?;
            redraw = false;
        }
        for event in window.next_events()? {
            let page = browsing.page(asked);
            let layout = Layout::new(&page, &ruler, area, browsing.scroll, 0);
            match event {
                Event::Button {
                    x,
                    y,
                    pressed: true,
                    ..
                } => {
                    finger = Some(Finger {
                        from: (x, y),
                        scroll: browsing.scroll,
                        dragging: false,
                    });
                    redraw = true;
                }
                Event::Motion { x, y, .. } => {
                    if let Some(f) = &mut finger {
                        let (dx, dy) = (x - f.from.0, y - f.from.1);
                        f.dragging |= dx.abs() > DRAG || dy.abs() > DRAG;
                        if f.dragging {
                            let to = i64::from(f.scroll) - i64::from(dy);
                            browsing.scroll = to.clamp(0, i64::from(layout.most())) as u32;
                            redraw = true;
                        }
                    }
                }
                Event::Button {
                    x,
                    y,
                    pressed: false,
                    ..
                } => {
                    redraw = true;
                    // A release with no press belongs to the tap that brought this up.
                    let tapped = finger.take().is_some_and(|f| !f.dragging);
                    if tapped
                        && let Some(Hit::Message(message)) = layout.tapped(x, y)
                        && !browsing.act(message, asked, requests)
                    {
                        break;
                    }
                }
                Event::Back { .. } => {
                    redraw = true;
                    let up = if browsing.above().is_some() {
                        Message::Up
                    } else {
                        Message::Cancel
                    };
                    if !browsing.act(up, asked, requests) {
                        break;
                    }
                }
                _ => {}
            }
        }
        // Gone home, or to another application.
        if requests.open(asked.number) && !shown(&asked.id)? {
            requests.cancel(asked.number);
        }
    }
    window.close()?;
    Ok(())
}

pub fn session(requests: &Arc<Requests>) -> Result<Infallible, Box<dyn Error>> {
    let fonts = Fonts::load()?;
    loop {
        let asked = requests.next();
        put(&fonts, requests, &asked)?;
    }
}
