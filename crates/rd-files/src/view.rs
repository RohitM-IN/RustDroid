//! How Files looks, and where on the screen its parts are.

use crate::disk::{Item, Root};
use crate::open::{Editor, Opened, Viewer};
use crate::{At, Category, Dialog, Files, Kind, Preview, Sure, date, items, size};
use rd_sdk::{Canvas, Font, Fonts, Glyph, HEIGHT, KEYBOARD, Rect, Screen, Theme, WIDTH};

pub const WHITE: u32 = 0xFF_FFFF;
const DANGER: u32 = 0xE5_484D;

pub const SEARCH: Rect = Rect::new(480, 56, 96, 96);
/// "More", or "All" while choosing.
pub const MORE: Rect = Rect::new(588, 56, 96, 96);
pub const SAVE: Rect = Rect::new(516, 56, 168, 96);
/// Puts the keyboard away.
pub const DONE: Rect = Rect::new(332, 56, 168, 96);
/// Where lists begin, below the heading.
const TOP: u32 = 248;
/// Where the text of the editor begins, and the height of its lines.
pub const PAGE: u32 = 176;
pub const LINE: u32 = 44;
/// A tile of the grid, and the space from one row of them to the next.
const TILE: u32 = 312;
const TALL: u32 = 300;
const STEP: u32 = 324;
/// A row of the list.
const ROW: u32 = 112;

pub const HERO: Rect = Rect::new(36, 200, 648, 300);
const SHARED: Rect = Rect::new(36, 690, 312, 210);
const CARD: Rect = Rect::new(372, 690, 312, 210);
const SHARED_ALONE: Rect = Rect::new(36, 690, 648, 210);
const SYSTEM: Rect = Rect::new(36, 920, 648, 130);
pub const FAVOURITES_TILE: Rect = Rect::new(36, 1070, 312, 130);
pub const BIN_TILE: Rect = Rect::new(372, 1070, 312, 130);

const BAR: Rect = Rect::new(36, 1216, 648, 128);
pub const ZOOM_OUT: Rect = Rect::new(36, 1232, 120, 104);
pub const ZOOM_IN: Rect = Rect::new(172, 1232, 120, 104);
pub const VIEW_DELETE: Rect = Rect::new(440, 1232, 244, 104);
pub const EXTRACT: Rect = Rect::new(180, 1232, 360, 104);
pub const FREE: Rect = Rect::new(36, 310, 648, 100);
const PROGRESS: Rect = Rect::new(36, 540, 648, 320);
pub const CANCEL_JOB: Rect = Rect::new(210, 730, 300, 100);

/// The chip of a category on the home screen.
pub fn chip(at: usize) -> Rect {
    Rect::new(36 + at as u32 * 166, 524, 150, 100)
}

/// Where a tap goes to that part of a text.
pub fn track(bottom: u32) -> Rect {
    Rect::new(WIDTH - 48, PAGE, 48, bottom - PAGE)
}

/// One of `count` actions in the bar at the bottom.
pub fn action(count: usize, at: usize) -> Rect {
    let width = BAR.width / count.max(1) as u32;
    Rect::new(BAR.x + at as u32 * width, BAR.y, width, BAR.height)
}

fn menu_sheet(count: usize) -> Rect {
    let height = count as u32 * 96 + 32;
    Rect::new(36, HEIGHT - 24 - height, 648, height)
}

/// One of `count` choices in a menu.
pub fn option(count: usize, at: usize) -> Rect {
    let sheet = menu_sheet(count);
    Rect::new(sheet.x, sheet.y + 16 + at as u32 * 96, sheet.width, 96)
}

/// The box of a question, above the keyboard if it asks for a name.
pub fn sheet(dialog: &Dialog) -> Rect {
    match dialog {
        Dialog::Name(..) => Rect::new(36, KEYBOARD - 340, 648, 316),
        _ => Rect::new(36, 1028, 648, 316),
    }
}

/// The two answers to a question.
pub fn buttons(sheet: Rect) -> [Rect; 2] {
    let y = sheet.y + sheet.height - 120;
    [
        Rect::new(sheet.x + 28, y, 284, 92),
        Rect::new(sheet.x + 336, y, 284, 92),
    ]
}

/// The row of one of the biggest things on the storage screen.
pub fn big(at: usize) -> Rect {
    Rect::new(36, 500 + at as u32 * ROW, 648, ROW)
}

impl Files {
    pub fn place_area(&self, root: Root) -> Rect {
        let card = self.roots.has(Root::Card);
        match root {
            Root::Shared if card => SHARED,
            Root::Shared => SHARED_ALONE,
            Root::Card => CARD,
            Root::System => SYSTEM,
        }
    }

    fn step(&self) -> (usize, u32, u32) {
        if self.rows {
            (1, ROW, ROW)
        } else {
            (2, TALL, STEP)
        }
    }

    pub fn most(&self) -> u32 {
        let (across, _, step) = self.step();
        let rows = self.items.len().div_ceil(across) as u32;
        let bar = if self.actions().is_empty() {
            0
        } else {
            BAR.height
        };
        (rows * step + bar).saturating_sub(HEIGHT - TOP - 80)
    }

    /// Where an entry is, if any of it shows below the heading.
    pub fn cell(&self, at: usize) -> Option<Rect> {
        let (across, height, step) = self.step();
        let x = 36 + (at % across) as u32 * (TILE + 24);
        let width = if self.rows { WIDTH - 72 } else { TILE };
        let y = (TOP + (at / across) as u32 * step).checked_sub(self.scroll)?;
        (y + height > TOP && y < HEIGHT).then(|| Rect::new(x, y, width, height))
    }

    pub fn entry_at(&self, x: i32, y: i32) -> Option<usize> {
        if y < TOP as i32 {
            return None;
        }
        (0..self.items.len()).find(|&at| self.cell(at).is_some_and(|a| a.contains(x, y)))
    }

    /// The way to where this is, from the home screen: how deep in its place each part is
    /// (`None` for home), its name and its chip.
    pub fn crumbs(&self) -> Vec<(Option<usize>, String, Rect)> {
        let mut parts = vec![(None, "Files".to_owned())];
        match &self.at {
            At::Home => return Vec::new(),
            At::Folder(root, rest) => {
                let path: Vec<String> = rest
                    .iter()
                    .map(|part| part.to_string_lossy().into_owned())
                    .collect();
                let deep = path.len();
                parts.push((Some(0), root.name().to_owned()));
                // Of the folders, the one above and this one.
                for depth in (deep.saturating_sub(1)..=deep).filter(|&depth| depth > 0) {
                    let name = &path[depth - 1];
                    let name = if depth + 1 == deep && depth > 1 {
                        format!("\u{2026} {name}")
                    } else {
                        name.clone()
                    };
                    parts.push((Some(depth), name));
                }
            }
            _ => parts.push((Some(0), self.title())),
        }
        let count = parts.len() as u32;
        let width = ((648 - (count - 1) * 24) / count).min(200);
        (0..)
            .zip(parts)
            .map(|(at, (depth, name))| {
                let area = Rect::new(36 + at * (width + 24), 168, width, 56);
                (depth, name, area)
            })
            .collect()
    }

    fn title(&self) -> String {
        if self.selecting {
            return format!("{} selected", self.selected.len());
        }
        match &self.at {
            At::Home => "Files".into(),
            At::Folder(root, rest) => rest.file_name().map_or_else(
                || root.name().into(),
                |name| name.to_string_lossy().into_owned(),
            ),
            At::Category(category) => category.name().into(),
            At::Favourites => "Favourites".into(),
            At::Bin => "Recycle bin".into(),
            At::Storage => "Storage".into(),
        }
    }
}

fn kind_colour(kind: Kind) -> u32 {
    match kind {
        Kind::Folder => 0xF0_A030,
        Kind::Picture => 0xD9_467A,
        Kind::Text => 0x2F_7DD1,
        Kind::Archive => 0x8B_5CF6,
        Kind::Other => 0x6B_7285,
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
        canvas.shadow(area, 40.0, 28, 20);
    }
    canvas.round(area, 40.0, theme.card, theme.card_alpha);
}

/// A panel over everything else.
fn raised(canvas: &mut Canvas, area: Rect, theme: Theme) {
    canvas.shadow(area, 48.0, 48, 110);
    canvas.round(area, 48.0, theme.bottom, 255);
    canvas.round(area, 48.0, theme.card, theme.card_alpha);
}

/// A rounded panel shading from one colour to another, corner to corner.
fn shaded(canvas: &mut Canvas, area: Rect, from: u32, to: u32) {
    const RADIUS: f32 = 48.0;
    canvas.shadow(area, RADIUS, 36, 40);
    let mix = |a: u32, b: u32, part: f32| {
        let channel = |shift: u32| {
            let (a, b) = ((a >> shift & 0xFF) as f32, (b >> shift & 0xFF) as f32);
            ((a + (b - a) * part) as u32) << shift
        };
        channel(16) | channel(8) | channel(0)
    };
    // How far past the straight edges a pixel is, along one side.
    let past = |at: u32, length: u32| {
        let at = at as f32 + 0.5;
        (RADIUS - at).max(at - (length as f32 - RADIUS)).max(0.0)
    };
    for y in 0..area.height {
        for x in 0..area.width {
            let part = (x + y) as f32 / (area.width + area.height) as f32;
            let corner = past(x, area.width).hypot(past(y, area.height));
            let cover = (RADIUS + 0.5 - corner).clamp(0.0, 1.0);
            if cover > 0.0 {
                let (x, y) = (area.x + x, area.y + y);
                let mut colour = mix(from, to, part);
                if cover < 1.0 {
                    colour = mix(canvas.colour_at(x, y), colour, cover);
                }
                canvas.fill(Rect::new(x, y, 1, 1), colour);
            }
        }
    }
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

/// A line of text centred in `area`.
fn label(canvas: &mut Canvas, font: &Font, text: &str, area: Rect, size: f32, rgb: u32) {
    let text = fit(font, text, area.width.saturating_sub(16), size);
    let x = area.x + area.width.saturating_sub(font.width(&text, size)) / 2;
    let y = area.y + area.height.saturating_sub(size as u32 * 6 / 5) / 2;
    canvas.text(font, &text, x, y, size, rgb);
}

/// A filled button.
fn button(screen: &mut Screen<'_>, area: Rect, text: &str, fill: u32, alpha: u8, ink: u32) {
    let radius = area.height as f32 / 2.0;
    screen.canvas.round(area, radius, fill, alpha);
    label(screen.canvas, &screen.fonts.semibold, text, area, 30.0, ink);
}

fn home(files: &Files, screen: &mut Screen<'_>) {
    let theme = screen.theme;
    let fonts = screen.fonts;
    let canvas = &mut *screen.canvas;
    let regular = &fonts.regular;
    canvas.text(&fonts.semibold, "Files", 40, 80, 80.0, theme.text);

    shaded(canvas, HERO, 0x5B_4BD6, 0xD9_467A);
    canvas.round(Rect::new(500, 220, 150, 150), 75.0, WHITE, 26);
    canvas.round(Rect::new(440, 290, 90, 90), 45.0, WHITE, 20);
    canvas.text(regular, "Stored by you", 76, 228, 28.0, 0xF1_E4FA);
    let summary = &files.summary;
    let total: u64 = summary.bytes.iter().sum();
    canvas.text(&fonts.semibold, &size(total), 72, 268, 80.0, WHITE);
    let count = match summary.files {
        1 => "1 file".into(),
        n => format!("{n} files"),
    };
    canvas.text(regular, &count, 76, 372, 28.0, 0xF1_E4FA);
    // One bar, shared out between the kinds of file.
    let colours = [WHITE, 0xFF_D166, 0x7F_E7DC, 0xC4_B5FD];
    canvas.round(Rect::new(76, 418, 568, 14), 7.0, WHITE, 60);
    let mut x = 76;
    for (at, &bytes) in summary.bytes.iter().enumerate() {
        let width = (bytes * 568).checked_div(total).unwrap_or(0) as u32;
        if width > 0 {
            let part = Rect::new(x, 418, width.min(644 - x), 14);
            canvas.round(part, 7.0, colours[at], 255);
            x += width;
        }
    }
    for (at, name) in ["Pictures", "Text", "Zip", "Other"].iter().enumerate() {
        let x = 76 + at as u32 * 146;
        canvas.round(Rect::new(x, 456, 16, 16), 8.0, colours[at], 255);
        canvas.text(regular, name, x + 28, 450, 24.0, WHITE);
    }

    let kinds = [Kind::Picture, Kind::Text, Kind::Archive, Kind::Other];
    for (at, (category, kind)) in Category::ALL.into_iter().zip(kinds).enumerate() {
        let area = chip(at);
        let colour = kind_colour(kind);
        canvas.round(area, 34.0, colour, 40);
        canvas.round(
            Rect::new(area.x + 62, area.y + 16, 26, 26),
            13.0,
            colour,
            255,
        );
        let below = Rect::new(area.x, area.y + 48, area.width, 44);
        label(
            canvas,
            &fonts.semibold,
            category.name(),
            below,
            24.0,
            theme.text,
        );
    }

    canvas.text(&fonts.semibold, "Locations", 44, 640, 30.0, theme.text);
    for &(root, count) in &summary.places {
        let area = files.place_area(root);
        surface(canvas, area, theme);
        let colour = match root {
            Root::Shared => 0x6D_5BD0,
            Root::Card => 0x17_9C8B,
            Root::System => 0x4A_5568,
        };
        let tile = Rect::new(area.x + 24, area.y + 24, 82, 82);
        canvas.round(tile, 41.0, colour, 255);
        let middle = (tile.x + 41, tile.y + 41);
        match root {
            Root::Shared => canvas.glyph(Glyph::Files, middle, 48, WHITE, colour),
            Root::System => canvas.glyph(Glyph::Settings, middle, 48, WHITE, colour),
            Root::Card => {
                let body = Rect::new(tile.x + 25, tile.y + 19, 32, 44);
                canvas.round(body, 8.0, WHITE, 255);
                for x in [6, 13, 20] {
                    let contact = Rect::new(body.x + x, body.y + 6, 5, 12);
                    canvas.round(contact, 2.5, colour, 255);
                }
            }
        }
        let (x, y) = if root == Root::System {
            (area.x + 130, area.y + 28)
        } else {
            (area.x + 28, area.y + 122)
        };
        canvas.text(&fonts.semibold, root.name(), x, y, 32.0, theme.text);
        let holds = if root == Root::System {
            "Read only".into()
        } else {
            items(count)
        };
        canvas.text(regular, &holds, x, y + 44, 24.0, theme.muted);
    }
    for (area, name, about) in [
        (FAVOURITES_TILE, "Favourites", items(files.favourites.len())),
        (BIN_TILE, "Recycle bin", "Deleted files".into()),
    ] {
        surface(canvas, area, theme);
        canvas.text(
            &fonts.semibold,
            name,
            area.x + 28,
            area.y + 28,
            32.0,
            theme.text,
        );
        canvas.text(regular, &about, area.x + 28, area.y + 76, 24.0, theme.muted);
    }
}

fn round_button(screen: &mut Screen<'_>, area: Rect, on: bool) {
    let theme = screen.theme;
    if on {
        screen.canvas.round(area, 48.0, theme.accent, 255);
    } else {
        screen
            .canvas
            .round(area, 48.0, theme.card, theme.card_alpha);
    }
}

/// What this is. There is no button to go back: swiping in from a side does that.
fn heading(screen: &mut Screen<'_>, title: &str, width: u32) {
    let theme = screen.theme;
    let fonts = screen.fonts;
    let title = fit(&fonts.semibold, title, width, 56.0);
    screen
        .canvas
        .text(&fonts.semibold, &title, 40, 70, 56.0, theme.text);
}

/// The path, each part of which can be tapped.
fn path_bar(files: &Files, screen: &mut Screen<'_>) {
    let theme = screen.theme;
    let fonts = screen.fonts;
    let crumbs = files.crumbs();
    let last = crumbs.len().saturating_sub(1);
    for (at, (_, name, area)) in crumbs.iter().enumerate() {
        let here = at == last;
        let (fill, alpha, ink) = if here {
            (theme.accent, 36, theme.accent)
        } else {
            (theme.card, theme.card_alpha, theme.muted)
        };
        screen.canvas.round(*area, 28.0, fill, alpha);
        label(screen.canvas, &fonts.semibold, name, *area, 24.0, ink);
        if !here {
            let x = area.x + area.width + 6;
            screen
                .canvas
                .text(&fonts.regular, "\u{203a}", x, area.y + 4, 36.0, theme.muted);
        }
    }
}

/// The top of a list: its buttons, its name, and the path or the search.
fn toolbar(files: &Files, screen: &mut Screen<'_>) {
    let theme = screen.theme;
    let fonts = screen.fonts;
    heading(screen, &files.title(), 420);
    let ink = theme.text;
    if files.selecting {
        round_button(screen, MORE, false);
        label(screen.canvas, &fonts.semibold, "All", MORE, 28.0, ink);
    } else {
        let searching = files.query.is_some();
        round_button(screen, SEARCH, searching);
        let lens = if searching { theme.on_accent } else { ink };
        screen
            .canvas
            .ring((SEARCH.x + 43, SEARCH.y + 43), 17.0, 3.0, lens, 255);
        for step in 0..14 {
            let dot = Rect::new(SEARCH.x + 54 + step, SEARCH.y + 54 + step, 6, 6);
            screen.canvas.round(dot, 3.0, lens, 255);
        }
        round_button(screen, MORE, false);
        for at in 0..3 {
            let dot = Rect::new(MORE.x + 44, MORE.y + 26 + at * 18, 9, 9);
            screen.canvas.round(dot, 4.5, ink, 255);
        }
    }
    if let Some(query) = &files.query {
        let area = Rect::new(36, 164, 648, 68);
        screen.field(area, query, "Search here and below", files.typing);
        return;
    }
    path_bar(files, screen);
}

fn about(files: &Files, item: &Item) -> String {
    // Away from its own folder, say where it is.
    let elsewhere = files.folder().as_deref() != item.path.parent() && files.at != At::Bin;
    let detail = if item.folder {
        "Folder".into()
    } else if files.sort == crate::Sort::Date {
        format!("{} \u{b7} {}", size(item.size), date(item.changed))
    } else {
        size(item.size)
    };
    match item.path.parent().filter(|_| elsewhere) {
        Some(parent) => format!("{detail} \u{b7} {}", files.roots.describe(parent)),
        None => detail,
    }
}

fn mark(files: &Files, canvas: &mut Canvas, area: Rect, item: &Item, theme: Theme) {
    if !files.selecting {
        return;
    }
    let chosen = files.selected.contains(&item.path);
    if chosen {
        canvas.round(area, 40.0, theme.accent, 48);
    }
    let y = if files.rows { area.y + 32 } else { area.y + 24 };
    let tick = Rect::new(area.x + area.width - 68, y, 44, 44);
    canvas.round(tick, 22.0, if chosen { theme.accent } else { WHITE }, 255);
    let inside = Rect::new(tick.x + 14, tick.y + 14, 16, 16);
    let dot = if chosen { theme.on_accent } else { 0xD0_D0D8 };
    canvas.round(inside, 8.0, dot, 255);
}

fn row(files: &Files, list: &mut Canvas, fonts: &Fonts, theme: Theme, item: &Item, area: Rect) {
    let kind = Kind::of(item);
    let tile = Rect::new(area.x + 8, area.y + 18, 76, 76);
    list.round(tile, 26.0, kind_colour(kind), 255);
    if item.folder {
        folder_mark(list, tile, WHITE);
    } else {
        let extension = fit(&fonts.semibold, &item.extension().to_uppercase(), 68, 22.0);
        label(list, &fonts.semibold, &extension, tile, 22.0, WHITE);
    }
    let x = area.x + 108;
    let name = fit(&fonts.semibold, &item.name, 460, 30.0);
    list.text(&fonts.semibold, &name, x, area.y + 22, 30.0, theme.text);
    let detail = fit(&fonts.regular, &about(files, item), 460, 24.0);
    list.text(&fonts.regular, &detail, x, area.y + 66, 24.0, theme.muted);
}

fn tile(files: &Files, list: &mut Canvas, fonts: &Fonts, theme: Theme, item: &Item, area: Rect) {
    let kind = Kind::of(item);
    let colour = kind_colour(kind);
    surface(list, area, theme);
    let window = Rect::new(area.x + 12, area.y + 12, area.width - 24, 180);
    list.round(window, 30.0, colour, 34);
    let preview = files.previews.get(&item.path).map(|(_, preview)| preview);
    match preview {
        Some(Preview::Picture(picture)) => {
            let inner = Rect::new(window.x + 16, window.y + 16, 256, 148);
            picture.0.draw(list, inner);
        }
        Some(Preview::Lines(lines)) if !lines.is_empty() => {
            for (at, line) in lines.iter().enumerate() {
                let line = fit(&fonts.regular, line, window.width - 40, 22.0);
                let y = window.y + 24 + at as u32 * 36;
                list.text(&fonts.regular, &line, window.x + 20, y, 22.0, theme.text);
            }
        }
        _ if item.folder => {
            let mark = Rect::new(window.x + 54, window.y, 180, 180);
            folder_mark(list, mark, colour);
        }
        _ => {
            let extension = item.extension().to_uppercase();
            label(list, &fonts.semibold, &extension, window, 44.0, colour);
        }
    }
    let x = area.x + 28;
    let name = fit(&fonts.semibold, &item.name, area.width - 56, 30.0);
    list.text(&fonts.semibold, &name, x, area.y + 210, 30.0, theme.text);
    let detail = fit(&fonts.regular, &about(files, item), area.width - 56, 24.0);
    list.text(&fonts.regular, &detail, x, area.y + 254, 24.0, theme.muted);
}

/// The entries, drawn apart so that they scroll away under the heading.
fn entries(files: &Files, screen: &mut Screen<'_>) {
    let theme = screen.theme;
    if files.items.is_empty() {
        let round = Rect::new(260, 520, 200, 200);
        screen.canvas.round(round, 100.0, theme.muted, 30);
        folder_mark(screen.canvas, Rect::new(285, 545, 150, 150), theme.muted);
        let empty = match (&files.query, &files.at) {
            (Some(_), _) => "No matches",
            (None, At::Favourites) => "Add a folder from its menu",
            _ => "Nothing here yet",
        };
        screen.centred(empty, 770, 34.0);
        return;
    }
    let mut list = Canvas::new(WIDTH, HEIGHT);
    list.gradient(theme.top, theme.bottom);
    for (at, item) in files.items.iter().enumerate() {
        let Some(area) = files.cell(at) else { continue };
        if files.rows {
            row(files, &mut list, screen.fonts, theme, item, area);
        } else {
            tile(files, &mut list, screen.fonts, theme, item, area);
        }
        mark(files, &mut list, area, item, theme);
    }
    screen.canvas.blit(&list, 0, 0, TOP - 16, HEIGHT - 60);
}

fn storage(files: &Files, screen: &mut Screen<'_>) {
    let theme = screen.theme;
    let fonts = screen.fonts;
    heading(screen, "Storage", 640);
    path_bar(files, screen);
    let total: u64 = files.summary.bytes.iter().sum();
    let used = format!("{} in {} files of yours", size(total), files.summary.files);
    screen
        .canvas
        .text(&fonts.regular, &used, 42, 250, 28.0, theme.muted);
    if files.usage.free.is_empty() {
        button(
            screen,
            FREE,
            "Show free space",
            theme.accent,
            36,
            theme.accent,
        );
    } else {
        let free: Vec<String> = files
            .usage
            .free
            .iter()
            .filter(|(at, _)| at == "/data" || at == "/sdcard")
            .map(|(at, bytes)| {
                let name = if at == "/sdcard" { "SD card" } else { "Device" };
                format!("{name}: {} free", size(*bytes))
            })
            .collect();
        surface(screen.canvas, FREE, theme);
        let free = free.join("   ");
        label(
            screen.canvas,
            &fonts.semibold,
            &free,
            FREE,
            28.0,
            theme.text,
        );
    }
    screen.canvas.text(
        &fonts.semibold,
        "Taking the most",
        44,
        444,
        30.0,
        theme.text,
    );
    let most = files.usage.biggest.first().map_or(1, |(_, b)| (*b).max(1));
    for (at, (item, bytes)) in files.usage.biggest.iter().enumerate() {
        let area = big(at);
        let name = fit(&fonts.semibold, &item.name, 440, 28.0);
        let canvas = &mut *screen.canvas;
        canvas.text(&fonts.semibold, &name, 48, area.y + 16, 28.0, theme.text);
        let held = size(*bytes);
        let x = 672 - fonts.regular.width(&held, 26.0);
        canvas.text(&fonts.regular, &held, x, area.y + 18, 26.0, theme.muted);
        let width = (bytes * 624 / most).max(14) as u32;
        canvas.round(Rect::new(48, area.y + 68, 624, 14), 7.0, theme.muted, 40);
        let colour = kind_colour(Kind::of(item));
        canvas.round(Rect::new(48, area.y + 68, width, 14), 7.0, colour, 255);
    }
}

fn footer(files: &Files, screen: &mut Screen<'_>) {
    let theme = screen.theme;
    let fonts = screen.fonts;
    let actions = files.actions();
    if actions.is_empty() {
        return;
    }
    screen.canvas.shadow(BAR, 56.0, 36, 70);
    screen.canvas.round(BAR, 56.0, theme.bottom, 255);
    screen.canvas.round(BAR, 56.0, theme.card, theme.card_alpha);
    for (at, name) in actions.iter().enumerate() {
        let ink = match *name {
            "Delete" => DANGER,
            "Paste here" | "Restore" => theme.accent,
            _ => theme.text,
        };
        let area = action(actions.len(), at);
        label(screen.canvas, &fonts.semibold, name, area, 28.0, ink);
    }
}

fn viewer(files: &Files, screen: &mut Screen<'_>, viewer: &Viewer) {
    let fonts = screen.fonts;
    let path = viewer.path();
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    screen.canvas.fill(Rect::new(0, 0, WIDTH, HEIGHT), 0);
    let title = fit(&fonts.semibold, &name, 640, 32.0);
    screen
        .canvas
        .text(&fonts.semibold, &title, 40, 68, 32.0, WHITE);
    let place = format!("{} of {}", viewer.at + 1, viewer.count());
    screen
        .canvas
        .text(&fonts.regular, &place, 40, 116, 26.0, 0xA0_A0A8);
    let area = Rect::new(0, 180, WIDTH, 1032);
    match &viewer.picture {
        Some(picture) => {
            picture
                .0
                .draw_zoomed(screen.canvas, area, viewer.zoom, viewer.moved);
        }
        None => label(
            screen.canvas,
            &fonts.semibold,
            "Cannot show this picture",
            area,
            32.0,
            WHITE,
        ),
    }
    button(screen, ZOOM_OUT, "\u{2212}", WHITE, 40, WHITE);
    button(screen, ZOOM_IN, "+", WHITE, 40, WHITE);
    if files.writable(&path) {
        button(screen, VIEW_DELETE, "Delete", DANGER, 255, WHITE);
    }
}

fn editor(files: &Files, screen: &mut Screen<'_>, editor: &Editor) {
    let theme = screen.theme;
    let fonts = screen.fonts;
    let font = &fonts.regular;
    let bottom = if files.typing { KEYBOARD } else { HEIGHT };
    let measure = |c: char| font.width(c.encode_utf8(&mut [0; 4]), 30.0);
    let (left, right) = (48, WIDTH - 52);
    let line = LINE as i32;
    let room = ((bottom - PAGE) / LINE) as usize;
    let doc = editor.doc.borrow();
    let mut window = editor.window.borrow_mut();

    // Turn the pixels scrolled into lines passed.
    while window.down >= line {
        let next = doc.lines(window.top, 2, left, right, &measure);
        let Some(next) = next.get(1) else {
            window.down = 0;
            break;
        };
        window.top = next.start;
        window.down -= line;
    }
    while window.down < 0 {
        let Some(before) = doc.line_before(window.top, left, right, &measure) else {
            window.down = 0;
            break;
        };
        window.top = before;
        window.down += line;
    }

    let mut lines = doc.lines(window.top, room + 2, left, right, &measure);
    // Bring the cursor into view when it has moved while typing.
    if files.typing && window.followed != Some(editor.cursor) {
        let seen = lines
            .iter()
            .take(room.saturating_sub(1))
            .any(|l| l.start <= editor.cursor && editor.cursor <= l.end);
        if !seen {
            let at = doc.lines(editor.cursor, 1, left, right, &measure);
            let mut top = at.first().map_or(0, |line| line.start);
            for _ in 0..room / 2 {
                top = doc.line_before(top, left, right, &measure).unwrap_or(top);
            }
            window.top = top;
            window.down = 0;
            lines = doc.lines(top, room + 2, left, right, &measure);
        }
        window.followed = Some(editor.cursor);
    }
    window.top = lines.first().map_or(0, |line| line.start);

    let mut page = Canvas::new(WIDTH, HEIGHT);
    page.gradient(theme.top, theme.bottom);
    // The line with the cursor on it is the last shown that begins at or before it.
    let on = lines
        .iter()
        .rposition(|l| l.start <= editor.cursor && editor.cursor <= l.end);
    for (at, shown) in lines.iter().enumerate() {
        let Some(y) = (PAGE + at as u32 * LINE).checked_sub(window.down as u32) else {
            continue;
        };
        page.text(font, &shown.text, left, y, 30.0, theme.text);
        if on == Some(at) && files.typing {
            let x = shown
                .ends
                .iter()
                .take_while(|(before, _)| *before < editor.cursor)
                .last()
                .map_or(left, |&(_, x)| x);
            page.fill(Rect::new(x, y, 3, 38), theme.accent);
        }
    }
    screen.canvas.blit(&page, 0, 0, PAGE, bottom);
    // How far through the text this is.
    let end = lines
        .iter()
        .take(room)
        .next_back()
        .map_or(0, |line| line.end);
    if window.top > 0 || end < doc.len() {
        let track = track(bottom);
        let height = u64::from(track.height - 80);
        let y = PAGE + (window.top * height / doc.len().max(1)) as u32;
        let thumb = Rect::new(WIDTH - 20, y, 10, 80);
        screen.canvas.round(thumb, 5.0, theme.muted, 160);
    }
    window.lines = lines;
    drop(window);

    let name = editor.path.file_name().unwrap_or_default();
    let name = fit(&fonts.semibold, &name.to_string_lossy(), 270, 36.0);
    screen
        .canvas
        .text(&fonts.semibold, &name, 40, 82, 36.0, theme.text);
    if files.typing {
        button(
            screen,
            DONE,
            "Done",
            theme.card,
            theme.card_alpha,
            theme.text,
        );
    }
    if !editor.writable {
        let x = 516;
        screen
            .canvas
            .text(&fonts.regular, "Read only", x, 90, 28.0, theme.muted);
    } else if editor.unsaved {
        button(screen, SAVE, "Save", theme.accent, 255, theme.on_accent);
    }
}

fn opened(files: &Files, screen: &mut Screen<'_>, open: &Opened) {
    let theme = screen.theme;
    let fonts = screen.fonts;
    match open {
        Opened::Picture(view) => viewer(files, screen, view),
        Opened::Text(text) => editor(files, screen, text),
        Opened::Archive(path, names) => {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            heading(screen, &name, 640);
            let count = items(names.len());
            screen
                .canvas
                .text(&fonts.regular, &count, 42, 150, 26.0, theme.muted);
            for (at, inside) in names.iter().take(20).enumerate() {
                let inside = fit(&fonts.regular, inside, 600, 28.0);
                let y = 220 + at as u32 * LINE;
                screen
                    .canvas
                    .text(&fonts.regular, &inside, 48, y, 28.0, theme.text);
            }
            if files.writable(path) {
                button(
                    screen,
                    EXTRACT,
                    "Extract here",
                    theme.accent,
                    255,
                    theme.on_accent,
                );
            }
        }
        Opened::Other(item) => {
            heading(screen, &item.name, 640);
            screen.centred("No preview for this file", 620, 32.0);
            button(screen, EXTRACT, "Details", theme.accent, 36, theme.accent);
        }
    }
}

fn menu(screen: &mut Screen<'_>, options: &[&str]) {
    let theme = screen.theme;
    let fonts = screen.fonts;
    raised(screen.canvas, menu_sheet(options.len()), theme);
    for (at, name) in options.iter().enumerate() {
        let area = option(options.len(), at);
        let ink = if name.starts_with("Empty") {
            DANGER
        } else {
            theme.text
        };
        screen
            .canvas
            .text(&fonts.semibold, name, area.x + 40, area.y + 30, 30.0, ink);
    }
}

fn question(files: &Files, screen: &mut Screen<'_>, dialog: &Dialog) {
    let theme = screen.theme;
    let fonts = screen.fonts;
    if let Dialog::Menu(options) = dialog {
        menu(screen, options);
        return;
    }
    if let Dialog::Details(rows) = dialog {
        let height = rows.len() as u32 * 68 + 130;
        let area = Rect::new(36, HEIGHT - 24 - height, 648, height);
        raised(screen.canvas, area, theme);
        screen.canvas.text(
            &fonts.semibold,
            "Details",
            72,
            area.y + 34,
            38.0,
            theme.text,
        );
        for (at, (what, value)) in rows.iter().enumerate() {
            let y = area.y + 110 + at as u32 * 68;
            screen
                .canvas
                .text(&fonts.regular, what, 72, y, 28.0, theme.muted);
            let value = fit(&fonts.regular, value, 420, 28.0);
            screen
                .canvas
                .text(&fonts.regular, &value, 232, y, 28.0, theme.text);
        }
        return;
    }
    let area = sheet(dialog);
    let (title, warning, [no, yes]) = match dialog {
        Dialog::Name(naming, _) => {
            let (title, yes) = match naming {
                crate::Naming::Folder => ("New folder", "Create"),
                crate::Naming::File => ("New text file", "Create"),
                crate::Naming::Rename(_) => ("Rename", "Rename"),
                crate::Naming::Archive(_) => ("Compress to zip", "Compress"),
            };
            (title.to_owned(), "", ["Cancel", yes])
        }
        Dialog::Confirm(Sure::Delete(paths)) => (
            format!("Delete {} for good?", items(paths.len())),
            "This cannot be undone.",
            ["Cancel", "Delete"],
        ),
        Dialog::Confirm(Sure::EmptyBin) => (
            "Empty the recycle bin?".to_owned(),
            "This cannot be undone.",
            ["Cancel", "Empty"],
        ),
        _ => ("Save changes?".to_owned(), "", ["Discard", "Save"]),
    };
    raised(screen.canvas, area, theme);
    let x = area.x + 36;
    screen
        .canvas
        .text(&fonts.semibold, &title, x, area.y + 34, 38.0, theme.text);
    if let Dialog::Name(_, name) = dialog {
        let field = Rect::new(area.x + 28, area.y + 100, area.width - 56, 80);
        screen.field(field, name, "Name", files.typing);
    }
    screen
        .canvas
        .text(&fonts.regular, warning, x, area.y + 116, 28.0, theme.muted);
    let destructive = matches!(dialog, Dialog::Confirm(_));
    let (fill, ink) = if destructive {
        (DANGER, WHITE)
    } else {
        (theme.accent, theme.on_accent)
    };
    let [cancel, done] = buttons(area);
    button(screen, cancel, no, theme.muted, 45, theme.text);
    button(screen, done, yes, fill, 255, ink);
}

fn progress(files: &Files, screen: &mut Screen<'_>) {
    let theme = screen.theme;
    let fonts = screen.fonts;
    raised(screen.canvas, PROGRESS, theme);
    let (done, total) = files.progress;
    let part = (done * 576).checked_div(total).unwrap_or(0).min(576) as u32;
    screen
        .canvas
        .text(&fonts.semibold, "Working", 72, 574, 38.0, theme.text);
    let percent = format!("{}%", part * 100 / 576);
    screen
        .canvas
        .text(&fonts.regular, &percent, 72, 636, 28.0, theme.muted);
    screen
        .canvas
        .round(Rect::new(72, 686, 576, 16), 8.0, theme.muted, 60);
    if part > 0 {
        let filled = Rect::new(72, 686, part.max(16), 16);
        screen.canvas.round(filled, 8.0, theme.accent, 255);
    }
    button(screen, CANCEL_JOB, "Cancel", theme.muted, 45, theme.text);
}

/// What the last action came to, over whatever is showing.
fn toast(files: &Files, screen: &mut Screen<'_>) {
    let theme = screen.theme;
    let fonts = screen.fonts;
    if files.note.is_empty() || files.dialog.is_some() {
        return;
    }
    let note = fit(&fonts.regular, &files.note, 560, 26.0);
    let width = fonts.regular.width(&note, 26.0) + 64;
    let pill = Rect::new((WIDTH - width) / 2, BAR.y - 80, width, 62);
    screen.canvas.round(pill, 31.0, theme.text, 235);
    label(screen.canvas, &fonts.regular, &note, pill, 26.0, theme.top);
}

pub fn draw(files: &Files, screen: &mut Screen<'_>) {
    match &files.open {
        Some(open) => opened(files, screen, open),
        None if files.at == At::Home => home(files, screen),
        None if files.at == At::Storage => storage(files, screen),
        None => {
            toolbar(files, screen);
            entries(files, screen);
            footer(files, screen);
        }
    }
    toast(files, screen);
    if let Some(dialog) = &files.dialog {
        question(files, screen, dialog);
    }
    if files.job.is_some() {
        progress(files, screen);
    }
}
