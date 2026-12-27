//! Files: the shared folder and the SD card, to look at or delete from, and the system's own
//! files, to look at.

use rd_sdk::{
    App, Canvas, Device, Font, Glyph, HEIGHT, Picture, Rect, Screen, Storage, Theme, WIDTH, wrap,
};

const BACK: Rect = Rect::new(36, 56, 96, 96);
const DELETE: Rect = Rect::new(36, 1240, 648, 100);
/// Where lists and file contents begin, below the heading.
const TOP: u32 = 280;
const ROW: u32 = 120;
/// A place on the first screen, and the space from one to the next.
const PLACE: u32 = 168;
const PLACES: u32 = 192;
const LINE: u32 = 44;
const WHITE: u32 = 0xFF_FFFF;
const DANGER: u32 = 0xE5_484D;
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

#[derive(Clone, Copy, PartialEq)]
enum Place {
    Shared,
    Card,
    System,
}

impl Place {
    const ALL: [Self; 3] = [Self::Shared, Self::Card, Self::System];

    fn name(self) -> &'static str {
        match self {
            Self::Shared => "Shared",
            Self::Card => "SD card",
            Self::System => "System",
        }
    }

    fn storage(self, device: &Device) -> Option<Storage> {
        match self {
            Self::Shared => device.shared(),
            Self::Card => device.card(),
            Self::System => device.system_files(),
        }
    }

    /// The colour of its tile, and what it holds.
    fn look(self) -> (u32, &'static str) {
        match self {
            Self::Shared => (0x6D_5BD0, "From your apps"),
            Self::Card => (0x17_9C8B, "Removable storage"),
            Self::System => (0x4A_5568, "Read only"),
        }
    }

    fn read_only(self) -> bool {
        self == Self::System
    }
}

#[derive(Clone, PartialEq)]
struct Entry {
    name: String,
    /// `None` for a folder.
    size: Option<u64>,
}

#[derive(Clone, PartialEq, Default)]
struct Files {
    /// The places this device has, shown until one is chosen.
    places: Vec<(Place, usize)>,
    place: Option<Place>,
    /// The folders gone into, from the place downwards.
    path: Vec<String>,
    entries: Vec<Entry>,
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

#[derive(Clone, Copy)]
enum Kind {
    Folder,
    Picture,
    Text,
    Other,
}

impl Kind {
    fn of(entry: &Entry) -> Self {
        if entry.size.is_none() {
            return Self::Folder;
        }
        let extension = entry.name.rsplit_once('.').map_or("", |(_, e)| e);
        match extension.to_ascii_lowercase().as_str() {
            "bmp" | "png" | "jpg" | "jpeg" => Self::Picture,
            "txt" | "md" | "toml" | "conf" | "sh" | "log" => Self::Text,
            _ => Self::Other,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Folder => "Folder",
            Self::Picture => "Picture",
            Self::Text => "Text",
            Self::Other => "File",
        }
    }

    fn colour(self) -> u32 {
        match self {
            Self::Folder => 0xF0_A030,
            Self::Picture => 0xD9_467A,
            Self::Text => 0x2F_7DD1,
            Self::Other => 0x6B_7285,
        }
    }

    /// The white symbol on its tile.
    fn mark(self, canvas: &mut Canvas, tile: Rect) {
        let (x, y) = (tile.x, tile.y);
        match self {
            Self::Folder => folder_mark(canvas, tile, WHITE),
            Self::Picture => {
                canvas.glyph(Glyph::Photos, (x + 38, y + 38), 48, WHITE, self.colour())
            }
            Self::Text | Self::Other => {
                canvas.round(Rect::new(x + 22, y + 16, 32, 44), 7.0, WHITE, 255);
                if matches!(self, Self::Text) {
                    for line in [28, 36, 44] {
                        let rule = Rect::new(x + 29, y + line, 18, 4);
                        canvas.round(rule, 2.0, self.colour(), 255);
                    }
                }
            }
        }
    }
}

/// A folder filling the middle of `area`.
fn folder_mark(canvas: &mut Canvas, area: Rect, rgb: u32) {
    let unit = |part: u32| area.width * part / 76;
    let tab = Rect::new(area.x + unit(16), area.y + unit(20), unit(22), unit(16));
    canvas.round(tab, unit(6) as f32, rgb, 255);
    let body = Rect::new(area.x + unit(16), area.y + unit(27), unit(44), unit(30));
    canvas.round(body, unit(7) as f32, rgb, 255);
}

/// A raised panel.
fn surface(canvas: &mut Canvas, area: Rect, theme: Theme) {
    if theme.is_light() {
        canvas.shadow(area, 36.0, 24, 22);
    }
    canvas.round(area, 36.0, theme.card, theme.card_alpha);
}

/// Says that a row leads on.
fn chevron(canvas: &mut Canvas, font: &Font, row: Rect, theme: Theme) {
    let x = row.x + row.width - 48;
    let y = (row.y + row.height / 2).saturating_sub(28);
    canvas.text(font, "\u{203a}", x, y, 44.0, theme.muted);
}

/// `text`, cut short if it is wider than `width`.
fn fit(font: &Font, text: &str, width: u32, size: f32) -> String {
    if font.width(text, size) <= width {
        return text.to_owned();
    }
    let mut kept = text.to_owned();
    while !kept.is_empty() && font.width(&format!("{kept}\u{2026}"), size) > width {
        kept.pop();
    }
    format!("{kept}\u{2026}")
}

fn items(count: usize) -> String {
    match count {
        1 => "1 item".into(),
        _ => format!("{count} items"),
    }
}

impl Files {
    /// The folder being looked at.
    fn folder(&self, device: &Device) -> Option<Storage> {
        let mut folder = self.place?.storage(device)?;
        for name in &self.path {
            folder = folder.folder(name)?;
        }
        Some(folder)
    }

    fn list(&mut self, device: &Device) {
        self.places = Place::ALL
            .into_iter()
            .filter_map(|place| {
                let names = place.storage(device)?.names();
                Some((place, names.map_or(0, |names| names.len())))
            })
            .collect();
        let folder = self.folder(device);
        self.entries = folder.map_or_else(Vec::new, |folder| {
            let mut entries: Vec<Entry> = folder
                .names()
                .unwrap_or_default()
                .into_iter()
                .map(|name| {
                    let size = match folder.folder(&name) {
                        Some(_) => None,
                        None => Some(folder.size(&name).unwrap_or(0)),
                    };
                    Entry { name, size }
                })
                .collect();
            // Folders first; each kind is already in order.
            entries.sort_by_key(|entry| entry.size.is_some());
            entries
        });
        self.scroll = self.scroll.min(self.most());
    }

    fn rows(&self) -> usize {
        match self.place {
            Some(_) => self.entries.len(),
            None => self.places.len(),
        }
    }

    fn step(&self) -> (u32, u32) {
        match self.place {
            Some(_) => (ROW, ROW),
            None => (PLACE, PLACES),
        }
    }

    fn most(&self) -> u32 {
        let (_, step) = self.step();
        (self.rows() as u32 * step).saturating_sub(HEIGHT - TOP - 80)
    }

    /// Where a row is, if any of it shows below the heading.
    fn row(&self, at: usize) -> Option<Rect> {
        let (height, step) = self.step();
        let y = (TOP + at as u32 * step).checked_sub(self.scroll)?;
        (y + height > TOP && y < HEIGHT).then(|| Rect::new(36, y, WIDTH - 72, height))
    }

    fn places(&self, screen: &mut Screen<'_>) {
        let theme = screen.theme;
        let fonts = screen.fonts;
        let canvas = &mut *screen.canvas;
        canvas.text(&fonts.semibold, "Files", 40, 96, 76.0, theme.text);
        canvas.text(&fonts.regular, "Browse", 44, 196, 30.0, theme.muted);
        for (at, &(place, count)) in self.places.iter().enumerate() {
            let Some(area) = self.row(at) else { continue };
            surface(canvas, area, theme);
            let (colour, about) = place.look();
            let tile = Rect::new(area.x + 28, area.y + 32, 104, 104);
            canvas.round(tile, 32.0, colour, 255);
            let middle = (tile.x + 52, tile.y + 52);
            match place {
                Place::Shared => canvas.glyph(Glyph::Files, middle, 64, WHITE, colour),
                Place::System => canvas.glyph(Glyph::Settings, middle, 64, WHITE, colour),
                Place::Card => {
                    let body = Rect::new(tile.x + 30, tile.y + 22, 44, 60);
                    canvas.round(body, 10.0, WHITE, 255);
                    for x in [8, 19, 30] {
                        let contact = Rect::new(body.x + x, body.y + 8, 6, 16);
                        canvas.round(contact, 3.0, colour, 255);
                    }
                }
            }
            let x = area.x + 164;
            canvas.text(
                &fonts.semibold,
                place.name(),
                x,
                area.y + 42,
                36.0,
                theme.text,
            );
            let holds = format!("{} \u{b7} {about}", items(count));
            canvas.text(&fonts.regular, &holds, x, area.y + 96, 26.0, theme.muted);
            chevron(canvas, &fonts.regular, area, theme);
        }
    }

    /// The list of a folder, drawn apart so that it scrolls away under the heading.
    fn list_view(&self, screen: &mut Screen<'_>) {
        let theme = screen.theme;
        let fonts = screen.fonts;
        if self.entries.is_empty() {
            folder_mark(screen.canvas, Rect::new(300, 520, 120, 120), theme.muted);
            screen.centred("Nothing here yet", 690, 34.0);
            return;
        }
        let mut list = Canvas::new(WIDTH, HEIGHT);
        list.gradient(theme.top, theme.bottom);
        let rows = self.entries.len() as u32;
        if let Some(y) = TOP.checked_sub(self.scroll.min(TOP)) {
            let height = (rows * ROW).saturating_sub(self.scroll - self.scroll.min(TOP));
            surface(&mut list, Rect::new(36, y, WIDTH - 72, height), theme);
        }
        for (at, entry) in self.entries.iter().enumerate() {
            let Some(area) = self.row(at) else { continue };
            let kind = Kind::of(entry);
            let tile = Rect::new(area.x + 24, area.y + 22, 76, 76);
            list.round(tile, 24.0, kind.colour(), 255);
            kind.mark(&mut list, tile);
            let x = area.x + 128;
            let name = fit(&fonts.semibold, &entry.name, 420, 30.0);
            list.text(&fonts.semibold, &name, x, area.y + 26, 30.0, theme.text);
            let about = entry.size.map_or_else(
                || "Folder".into(),
                |bytes| format!("{} \u{b7} {}", size(bytes), kind.name()),
            );
            list.text(&fonts.regular, &about, x, area.y + 72, 24.0, theme.muted);
            if entry.size.is_none() {
                chevron(&mut list, &fonts.regular, area, theme);
            }
            if at + 1 < self.entries.len() {
                let rule = Rect::new(x, area.y + ROW - 1, area.width - 128, 1);
                list.round(rule, 0.0, theme.muted, 60);
            }
        }
        screen.canvas.blit(&list, 0, 0, TOP, HEIGHT - 60);
    }

    /// The way back, what this is, and a line about it.
    fn heading(screen: &mut Screen<'_>, title: &str, about: &str) {
        let theme = screen.theme;
        let fonts = screen.fonts;
        screen
            .canvas
            .round(BACK, 48.0, theme.card, theme.card_alpha);
        screen.canvas.chevron_left(BACK, theme.text);
        let title = fit(&fonts.semibold, title, WIDTH - 80, 48.0);
        screen
            .canvas
            .text(&fonts.semibold, &title, 40, 176, 48.0, theme.text);
        let about = fit(&fonts.regular, about, WIDTH - 80, 26.0);
        screen
            .canvas
            .text(&fonts.regular, &about, 42, 236, 26.0, theme.muted);
    }
}

impl App for Files {
    fn draw(&self, screen: &mut Screen<'_>) {
        let theme = screen.theme;
        let fonts = screen.fonts;
        let Some(place) = self.place else {
            self.places(screen);
            return;
        };
        let Some(open) = &self.open else {
            let title = self.path.last().map_or(place.name(), String::as_str);
            let mut crumbs = place.name().to_owned();
            for folder in &self.path {
                crumbs = format!("{crumbs} \u{203a} {folder}");
            }
            let about = format!("{crumbs} \u{b7} {}", items(self.entries.len()));
            Self::heading(screen, title, &about);
            self.list_view(screen);
            return;
        };
        let mut about = place.name().to_owned();
        if place.read_only() {
            about.push_str(" \u{b7} Read only");
        }
        Self::heading(screen, &open.name, &about);
        let sheet = Rect::new(36, TOP, WIDTH - 72, 920);
        surface(screen.canvas, sheet, theme);
        match &open.contents {
            Contents::Text(text) => {
                let font = &fonts.regular;
                let lines = wrap(text, WIDTH - 136, |line| font.width(line, 30.0));
                let room = ((sheet.height - 64) / LINE) as usize;
                for (y, line) in (TOP + 36..)
                    .step_by(LINE as usize)
                    .zip(lines.iter().take(room))
                {
                    screen.canvas.text(font, line, 68, y, 30.0, theme.text);
                }
            }
            Contents::Picture(picture) => picture.draw(screen.canvas, sheet),
            Contents::Unreadable => screen.centred("No preview for this file", 720, 32.0),
        }
        if !place.read_only() {
            let (label, fill, ink) = if open.sure {
                ("Tap again to delete", 255, WHITE)
            } else {
                ("Delete", 36, DANGER)
            };
            screen.canvas.round(DELETE, 50.0, DANGER, fill);
            let font = &fonts.semibold;
            let x = (WIDTH - font.width(label, 32.0)) / 2;
            screen.canvas.text(font, label, x, DELETE.y + 30, 32.0, ink);
        }
    }

    fn start(&mut self, device: &mut Device) {
        self.list(device);
    }

    fn tap(&mut self, x: i32, y: i32, device: &mut Device) {
        let Some(place) = self.place else {
            let tapped =
                (0..self.places.len()).find(|&at| self.row(at).is_some_and(|a| a.contains(x, y)));
            if let Some(at) = tapped {
                self.place = Some(self.places[at].0);
                self.scroll = 0;
                self.list(device);
                println!("[FILES] place: {}", self.places[at].0.name());
            }
            return;
        };
        if BACK.contains(x, y) {
            self.back();
            self.list(device);
            return;
        }
        let Some(folder) = self.folder(device) else {
            return;
        };
        if let Some(open) = &mut self.open {
            if DELETE.contains(x, y) && !place.read_only() {
                if !open.sure {
                    open.sure = true;
                    return;
                }
                if folder.remove(&open.name).is_ok() {
                    self.open = None;
                    self.list(device);
                    println!("[FILES] deleted: {}", self.entries.len());
                }
            }
        } else if y >= TOP as i32
            && let Some((_, entry)) = (self.entries.iter().enumerate())
                .find(|&(at, _)| self.row(at).is_some_and(|a| a.contains(x, y)))
        {
            let name = entry.name.clone();
            if entry.size.is_none() {
                println!("[FILES] folder {name}");
                self.path.push(name);
                self.scroll = 0;
                self.list(device);
            } else {
                println!("[FILES] opened {name}");
                self.open = Some(Open {
                    contents: read(&folder, &name),
                    name,
                    sure: false,
                });
            }
        }
    }

    fn drag(&mut self, dy: i32) {
        if self.open.is_none() {
            let to = i64::from(self.scroll) - i64::from(dy);
            self.scroll = to.clamp(0, i64::from(self.most())) as u32;
        }
    }

    fn back(&mut self) -> bool {
        let went =
            self.open.take().is_some() || self.path.pop().is_some() || self.place.take().is_some();
        self.scroll = 0;
        if went {
            println!("[FILES] back");
        }
        went
    }

    // Others add to the folders while this one is away. Also runs after going back.
    fn update(&mut self, device: &mut Device) {
        let before = self.entries.len();
        self.list(device);
        if before != self.entries.len() {
            println!("[FILES] listed: {}", self.entries.len());
        }
    }
}

fn main() {
    rd_sdk::run(Files::default())
}
