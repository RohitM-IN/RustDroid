//! How Files looks.

use crate::{
    ALL, ASK, BACK, BAR, Contents, DANGER, DELETE, Dialog, Files, HERO, Kind, LINE, NEW, Place,
    Preview, SEARCH, SORT, SURE, TOP, WHITE, items, size,
};
use rd_sdk::{Canvas, Font, Glyph, HEIGHT, Rect, Screen, Theme, WIDTH, wrap};

/// The Cancel and Done of a box that asks something.
pub fn buttons(sheet: Rect) -> [Rect; 2] {
    let y = sheet.y + sheet.height - 120;
    [
        Rect::new(sheet.x + 28, y, 284, 92),
        Rect::new(sheet.x + 336, y, 284, 92),
    ]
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

impl Files {
    fn home(&self, screen: &mut Screen<'_>) {
        let theme = screen.theme;
        let fonts = screen.fonts;
        let canvas = &mut *screen.canvas;
        canvas.text(&fonts.semibold, "Files", 40, 88, 80.0, theme.text);

        shaded(canvas, HERO, 0x5B_4BD6, 0xD9_467A);
        canvas.round(Rect::new(500, 232, 160, 160), 80.0, WHITE, 26);
        canvas.round(Rect::new(440, 300, 100, 100), 50.0, WHITE, 20);
        let regular = &fonts.regular;
        canvas.text(regular, "Stored by you", 76, 246, 28.0, 0xF1_E4FA);
        let total: u64 = self.usage.bytes.iter().sum();
        canvas.text(&fonts.semibold, &size(total), 72, 292, 88.0, WHITE);
        let files = match self.usage.files {
            1 => "1 file".into(),
            n => format!("{n} files"),
        };
        canvas.text(regular, &files, 76, 406, 28.0, 0xF1_E4FA);
        // One bar, shared out between the kinds of file.
        let colours = [WHITE, 0xFF_D166, 0x7F_E7DC];
        canvas.round(Rect::new(76, 456, 568, 16), 8.0, WHITE, 60);
        let mut x = 76;
        for (at, &bytes) in self.usage.bytes.iter().enumerate() {
            let width = (bytes * 568).checked_div(total).unwrap_or(0) as u32;
            if width > 0 {
                let part = Rect::new(x, 456, width.min(644 - x), 16);
                canvas.round(part, 8.0, colours[at], 255);
                x += width;
            }
        }
        for (at, label) in ["Pictures", "Text", "Other"].iter().enumerate() {
            let x = 76 + at as u32 * 190;
            canvas.round(Rect::new(x, 500, 18, 18), 9.0, colours[at], 255);
            canvas.text(regular, label, x + 30, 494, 26.0, WHITE);
        }

        canvas.text(&fonts.semibold, "Locations", 44, 574, 34.0, theme.text);
        for &(place, count) in &self.places {
            let area = self.place_area(place);
            surface(canvas, area, theme);
            let (colour, about) = place.look();
            let wide = place == Place::System;
            let top = if wide { 27 } else { 28 };
            let tile = Rect::new(area.x + 28, area.y + top, 96, 96);
            canvas.round(tile, 48.0, colour, 255);
            let middle = (tile.x + 48, tile.y + 48);
            match place {
                Place::Shared => canvas.glyph(Glyph::Files, middle, 56, WHITE, colour),
                Place::System => canvas.glyph(Glyph::Settings, middle, 56, WHITE, colour),
                Place::Card => {
                    let body = Rect::new(tile.x + 29, tile.y + 22, 38, 52);
                    canvas.round(body, 9.0, WHITE, 255);
                    for x in [7, 16, 25] {
                        let contact = Rect::new(body.x + x, body.y + 7, 6, 14);
                        canvas.round(contact, 3.0, colour, 255);
                    }
                }
            }
            let (x, y) = if wide {
                (area.x + 150, area.y + 36)
            } else {
                (area.x + 30, area.y + 154)
            };
            canvas.text(&fonts.semibold, place.name(), x, y, 36.0, theme.text);
            let holds = if wide { about.into() } else { items(count) };
            canvas.text(regular, &holds, x, y + 54, 26.0, theme.muted);
        }
    }

    fn tile(&self, list: &mut Canvas, fonts: &rd_sdk::Fonts, theme: Theme, at: usize, area: Rect) {
        let entry = &self.entries[at];
        let chosen = self.selected.contains(&entry.name);
        let kind = Kind::of(entry);
        let colour = kind.colour();
        surface(list, area, theme);
        let window = Rect::new(area.x + 12, area.y + 12, area.width - 24, 180);
        list.round(window, 30.0, colour, 34);
        match &entry.preview {
            Preview::Picture(picture) => {
                let inner = Rect::new(window.x + 16, window.y + 16, 256, 148);
                picture.draw(list, inner);
            }
            Preview::Lines(lines) => {
                for (row, line) in lines.iter().enumerate() {
                    let line = fit(&fonts.regular, line, window.width - 40, 22.0);
                    let y = window.y + 24 + row as u32 * 36;
                    list.text(&fonts.regular, &line, window.x + 20, y, 22.0, theme.text);
                }
            }
            Preview::None if entry.size.is_none() => {
                let mark = Rect::new(window.x + 54, window.y, 180, 180);
                folder_mark(list, mark, colour);
            }
            Preview::None => {
                let extension = entry.name.rsplit_once('.').map_or("file", |(_, e)| e);
                let label = fit(&fonts.semibold, &extension.to_uppercase(), 240, 44.0);
                let x = window.x + (window.width - fonts.semibold.width(&label, 44.0)) / 2;
                list.text(&fonts.semibold, &label, x, window.y + 62, 44.0, colour);
            }
        }
        if !self.selected.is_empty() {
            if chosen {
                list.round(area, 40.0, theme.accent, 48);
            }
            let tick = Rect::new(area.x + area.width - 68, area.y + 24, 44, 44);
            list.round(tick, 22.0, if chosen { theme.accent } else { WHITE }, 255);
            let inside = Rect::new(tick.x + 14, tick.y + 14, 16, 16);
            let dot = if chosen { theme.on_accent } else { 0xD0_D0D8 };
            list.round(inside, 8.0, dot, 255);
        }
        let x = area.x + 28;
        let name = fit(&fonts.semibold, &entry.name, area.width - 56, 30.0);
        list.text(&fonts.semibold, &name, x, area.y + 210, 30.0, theme.text);
        let about = entry.size.map_or_else(|| "Folder".into(), size);
        list.text(&fonts.regular, &about, x, area.y + 254, 24.0, theme.muted);
    }

    /// The tiles of a folder, drawn apart so that they scroll away under the heading.
    fn grid(&self, screen: &mut Screen<'_>) {
        let theme = screen.theme;
        let shown = self.shown();
        if shown.is_empty() {
            let round = Rect::new(260, 520, 200, 200);
            screen.canvas.round(round, 100.0, theme.muted, 30);
            folder_mark(screen.canvas, Rect::new(285, 545, 150, 150), theme.muted);
            let empty = if self.entries.is_empty() {
                "Nothing here yet"
            } else {
                "No matches"
            };
            screen.centred(empty, 770, 34.0);
            return;
        }
        let mut list = Canvas::new(WIDTH, HEIGHT);
        list.gradient(theme.top, theme.bottom);
        for (cell, at) in shown.into_iter().enumerate() {
            if let Some(area) = self.cell(cell) {
                self.tile(&mut list, screen.fonts, theme, at, area);
            }
        }
        screen.canvas.blit(&list, 0, 0, TOP - 16, HEIGHT - 60);
    }

    /// A round button.
    fn round(screen: &mut Screen<'_>, area: Rect, on: bool) {
        let theme = screen.theme;
        if on {
            screen.canvas.round(area, 48.0, theme.accent, 255);
        } else {
            screen
                .canvas
                .round(area, 48.0, theme.card, theme.card_alpha);
        }
    }

    /// The way back, and what this is.
    fn heading(screen: &mut Screen<'_>, title: &str) {
        let theme = screen.theme;
        let fonts = screen.fonts;
        Self::round(screen, BACK, false);
        screen.canvas.chevron_left(BACK, theme.text);
        let title = fit(&fonts.semibold, title, WIDTH - 80, 56.0);
        screen
            .canvas
            .text(&fonts.semibold, &title, 40, 164, 56.0, theme.text);
    }

    /// The top of a folder: its buttons, its name, and the path or the search.
    fn toolbar(&self, screen: &mut Screen<'_>, place: Place) {
        let theme = screen.theme;
        let fonts = screen.fonts;
        let title = if self.selected.is_empty() {
            self.path.last().map_or(place.name(), String::as_str).into()
        } else {
            format!("{} selected", self.selected.len())
        };
        Self::heading(screen, &title);
        let ink = theme.text;
        if self.selected.is_empty() {
            let searching = self.query.is_some();
            Self::round(screen, SEARCH, searching);
            let lens = if searching { theme.on_accent } else { ink };
            let middle = (SEARCH.x + 43, SEARCH.y + 43);
            screen.canvas.ring(middle, 17.0, 3.0, lens, 255);
            for step in 0..14 {
                let dot = Rect::new(SEARCH.x + 54 + step, SEARCH.y + 54 + step, 6, 6);
                screen.canvas.round(dot, 3.0, lens, 255);
            }
            Self::round(screen, SORT, false);
            for (row, width) in [(0, 40), (1, 28), (2, 16)] {
                let bar = Rect::new(SORT.x + 28, SORT.y + 32 + row * 13, width, 6);
                screen.canvas.round(bar, 3.0, ink, 255);
            }
            if !place.read_only() {
                Self::round(screen, NEW, false);
                let across = Rect::new(NEW.x + 30, NEW.y + 45, 36, 6);
                screen.canvas.round(across, 3.0, ink, 255);
                let down = Rect::new(NEW.x + 45, NEW.y + 30, 6, 36);
                screen.canvas.round(down, 3.0, ink, 255);
            }
        } else {
            Self::round(screen, ALL, false);
            screen
                .canvas
                .text(&fonts.semibold, "All", ALL.x + 26, ALL.y + 32, 28.0, ink);
        }
        if let Some(query) = &self.query {
            let area = Rect::new(36, 232, 648, 68);
            screen.field(area, query, "Search this folder", self.typing);
            return;
        }
        let crumbs = self.crumbs();
        let last = crumbs.len().saturating_sub(1);
        for (at, (_, label, area)) in crumbs.iter().enumerate() {
            let here = at == last;
            let (fill, alpha, ink) = if here {
                (theme.accent, 36, theme.accent)
            } else {
                (theme.card, theme.card_alpha, theme.muted)
            };
            screen.canvas.round(*area, 28.0, fill, alpha);
            let label = fit(&fonts.semibold, label, area.width - 32, 24.0);
            let x = area.x + (area.width - fonts.semibold.width(&label, 24.0)) / 2;
            screen
                .canvas
                .text(&fonts.semibold, &label, x, area.y + 15, 24.0, ink);
            if !here {
                let x = area.x + area.width + 6;
                screen
                    .canvas
                    .text(&fonts.regular, "\u{203a}", x, area.y + 4, 36.0, theme.muted);
            }
        }
    }

    /// The actions at the bottom, and what the last one came to.
    fn footer(&self, screen: &mut Screen<'_>) {
        let theme = screen.theme;
        let fonts = screen.fonts;
        if !self.note.is_empty() {
            let note = fit(&fonts.regular, &self.note, 560, 26.0);
            let width = fonts.regular.width(&note, 26.0) + 64;
            let y = if self.has_bar() {
                BAR.y - 84
            } else {
                BAR.y + 36
            };
            let pill = Rect::new((WIDTH - width) / 2, y, width, 62);
            screen.canvas.round(pill, 31.0, theme.text, 230);
            let x = pill.x + 32;
            screen
                .canvas
                .text(&fonts.regular, &note, x, y + 17, 26.0, theme.top);
        }
        let actions = self.actions();
        if actions.is_empty() {
            return;
        }
        screen.canvas.shadow(BAR, 56.0, 36, 70);
        screen.canvas.round(BAR, 56.0, theme.bottom, 255);
        screen.canvas.round(BAR, 56.0, theme.card, theme.card_alpha);
        for (label, area) in actions {
            let ink = match label {
                "Delete" => DANGER,
                "Paste here" => theme.accent,
                _ => theme.text,
            };
            let x = area.x + (area.width - fonts.semibold.width(label, 28.0)) / 2;
            screen
                .canvas
                .text(&fonts.semibold, label, x, area.y + 46, 28.0, ink);
        }
    }

    /// The box asking for a name, or whether to delete.
    fn question(&self, screen: &mut Screen<'_>, dialog: &Dialog) {
        let theme = screen.theme;
        let fonts = screen.fonts;
        let (sheet, title, done) = match dialog {
            Dialog::NewFolder(_) => (ASK, "New folder".to_owned(), "Create"),
            Dialog::Rename { .. } => (ASK, "Rename".to_owned(), "Rename"),
            Dialog::Delete => {
                let title = format!("Delete {}?", items(self.selected.len()));
                (SURE, title, "Delete")
            }
        };
        screen.canvas.shadow(sheet, 48.0, 48, 110);
        screen.canvas.round(sheet, 48.0, theme.bottom, 255);
        screen
            .canvas
            .round(sheet, 48.0, theme.card, theme.card_alpha);
        let x = sheet.x + 36;
        screen
            .canvas
            .text(&fonts.semibold, &title, x, sheet.y + 34, 38.0, theme.text);
        let field = Rect::new(sheet.x + 28, sheet.y + 100, sheet.width - 56, 80);
        match dialog {
            Dialog::NewFolder(name) => screen.field(field, name, "Name", true),
            Dialog::Rename { to, .. } => screen.field(field, to, "Name", true),
            Dialog::Delete => {
                let warning = "This cannot be undone.";
                screen
                    .canvas
                    .text(&fonts.regular, warning, x, field.y + 16, 28.0, theme.muted);
            }
        }
        let [cancel, yes] = buttons(sheet);
        let fill = if *dialog == Dialog::Delete {
            DANGER
        } else {
            theme.accent
        };
        screen.canvas.round(cancel, 46.0, theme.muted, 45);
        screen.canvas.round(yes, 46.0, fill, 255);
        let ink = if *dialog == Dialog::Delete {
            WHITE
        } else {
            theme.on_accent
        };
        for (area, label, ink) in [(cancel, "Cancel", theme.text), (yes, done, ink)] {
            let x = area.x + (area.width - fonts.semibold.width(label, 30.0)) / 2;
            screen
                .canvas
                .text(&fonts.semibold, label, x, area.y + 28, 30.0, ink);
        }
    }
}

pub fn draw(files: &Files, screen: &mut Screen<'_>) {
    let theme = screen.theme;
    let fonts = screen.fonts;
    let Some(place) = files.place else {
        files.home(screen);
        return;
    };
    let Some(open) = &files.open else {
        files.toolbar(screen, place);
        files.grid(screen);
        files.footer(screen);
        if let Some(dialog) = &files.dialog {
            files.question(screen, dialog);
        }
        return;
    };
    let mut about = place.name().to_owned();
    if place.read_only() {
        about.push_str("  \u{b7}  Read only");
    }
    Files::heading(screen, &open.name);
    screen
        .canvas
        .text(&fonts.regular, &about, 42, 248, 26.0, theme.muted);
    let sheet = Rect::new(36, TOP + 8, WIDTH - 72, 900);
    surface(screen.canvas, sheet, theme);
    match &open.contents {
        Contents::Text(text) => {
            let font = &fonts.regular;
            let lines = wrap(text, WIDTH - 136, |line| font.width(line, 30.0));
            let room = ((sheet.height - 64) / LINE) as usize;
            for (y, line) in (sheet.y + 36..)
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
            ("Confirm delete", 255, WHITE)
        } else {
            ("Delete", 36, DANGER)
        };
        screen.canvas.round(DELETE, 50.0, DANGER, fill);
        let font = &fonts.semibold;
        let x = (WIDTH - font.width(label, 32.0)) / 2;
        screen.canvas.text(font, label, x, DELETE.y + 30, 32.0, ink);
    }
}
