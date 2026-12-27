//! Files: what applications have exported to the shared folder, to look at or delete.

use rd_sdk::{App, Device, HEIGHT, Picture, Rect, Screen, Storage, WIDTH, wrap};

const BACK: Rect = Rect::new(36, 56, 160, 80);
const DELETE: Rect = Rect::new(444, 56, 240, 80);
const TOP: u32 = 180;
const ROW: u32 = 128;
const LINE: u32 = 44;
/// Anything larger is listed but not read.
const LARGEST: u64 = 8 << 20;

#[derive(Clone, PartialEq)]
enum Contents {
    Text(String),
    Picture(Picture),
    Unreadable,
}

#[derive(Clone, PartialEq)]
struct Open {
    name: String,
    contents: Contents,
    /// Delete has been tapped once; tapping it again does it.
    sure: bool,
}

#[derive(Clone, PartialEq, Default)]
struct Files {
    /// Each file and its size.
    files: Vec<(String, u64)>,
    open: Option<Open>,
    scroll: u32,
}

fn size(bytes: u64) -> String {
    match bytes {
        0..1024 => format!("{bytes} bytes"),
        1024..0x10_0000 => format!("{} KB", bytes >> 10),
        _ => format!("{:.1} MB", bytes as f64 / f64::from(1 << 20)),
    }
}

fn read(storage: &Storage, name: &str) -> Contents {
    if storage.size(name).is_none_or(|bytes| bytes > LARGEST) {
        return Contents::Unreadable;
    }
    let Ok(Some(bytes)) = storage.read(name) else {
        return Contents::Unreadable;
    };
    if let Some(picture) = Picture::decode(&bytes) {
        return Contents::Picture(picture);
    }
    String::from_utf8(bytes).map_or(Contents::Unreadable, Contents::Text)
}

impl Files {
    fn list(&mut self, storage: &Storage) {
        self.files = storage
            .names()
            .unwrap_or_default()
            .into_iter()
            .map(|name| {
                let bytes = storage.size(&name).unwrap_or(0);
                (name, bytes)
            })
            .collect();
        self.scroll = self.scroll.min(self.most());
    }

    fn most(&self) -> u32 {
        (self.files.len() as u32 * ROW).saturating_sub(HEIGHT - TOP)
    }

    fn row(&self, at: usize) -> Option<Rect> {
        let y = (TOP + at as u32 * ROW).checked_sub(self.scroll)?;
        (TOP..HEIGHT)
            .contains(&y)
            .then(|| Rect::new(36, y, WIDTH - 72, ROW - 16))
    }
}

impl App for Files {
    fn draw(&self, screen: &mut Screen) {
        let theme = screen.theme;
        let font = &screen.fonts.regular;
        let Some(open) = &self.open else {
            screen.title("Files");
            if self.files.is_empty() {
                screen.centred("No shared files yet", 600, 36.0);
                screen.centred("Export from Notes or Sketch", 660, 28.0);
            }
            for (at, (name, bytes)) in self.files.iter().enumerate() {
                let Some(area) = self.row(at) else {
                    continue;
                };
                screen.card(area);
                let y = area.y + 20;
                screen.canvas.text(font, name, 68, y, 32.0, theme.text);
                screen
                    .canvas
                    .text(font, &size(*bytes), 68, y + 46, 24.0, theme.muted);
            }
            return;
        };
        screen.button(BACK, "Back");
        screen.button(DELETE, if open.sure { "Tap again" } else { "Delete" });
        screen.centred(&open.name, TOP - 16, 28.0);
        match &open.contents {
            Contents::Text(text) => {
                let lines = wrap(text, WIDTH - 136, |line| font.width(line, 30.0));
                let room = ((HEIGHT - TOP - 80) / LINE) as usize;
                for (y, line) in (TOP + 48..)
                    .step_by(LINE as usize)
                    .zip(lines.iter().take(room))
                {
                    screen.canvas.text(font, line, 68, y, 30.0, theme.text);
                }
            }
            Contents::Picture(picture) => {
                picture.draw(screen.canvas, Rect::new(36, TOP + 48, WIDTH - 72, 1100));
            }
            Contents::Unreadable => screen.centred("Cannot show this file", 600, 32.0),
        }
    }

    fn tap(&mut self, x: i32, y: i32, device: &mut Device) {
        let Some(storage) = device.shared() else {
            return;
        };
        if let Some(open) = &mut self.open {
            if BACK.contains(x, y) {
                self.open = None;
            } else if DELETE.contains(x, y) {
                if !open.sure {
                    open.sure = true;
                    return;
                }
                if storage.remove(&open.name).is_ok() {
                    self.open = None;
                    self.list(&storage);
                    println!("[FILES] deleted: {}", self.files.len());
                }
            }
        } else if let Some((name, _)) = (self.files.iter().enumerate())
            .find(|&(at, _)| self.row(at).is_some_and(|a| a.contains(x, y)))
            .map(|(_, file)| file)
        {
            println!("[FILES] opened {name}");
            self.open = Some(Open {
                name: name.clone(),
                contents: read(&storage, name),
                sure: false,
            });
        }
    }

    fn drag(&mut self, dy: i32) {
        if self.open.is_none() {
            let to = i64::from(self.scroll) - i64::from(dy);
            self.scroll = to.clamp(0, i64::from(self.most())) as u32;
        }
    }

    fn back(&mut self) -> bool {
        self.open.take().is_some()
    }

    // Others add to the folder while this one is away.
    fn update(&mut self, device: &mut Device) {
        if let Some(storage) = device.shared() {
            let before = self.files.len();
            self.list(&storage);
            if before != self.files.len() {
                println!("[FILES] listed: {}", self.files.len());
            }
        }
    }
}

fn main() {
    rd_sdk::run(Files::default())
}
