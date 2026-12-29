//! The songs and folders, and the small player under them.

use super::*;
use crate::art::{self, fitted};
use crate::library::Folder;
use crate::player::{Motions, Music};
use rd_sdk::{Canvas, Fonts, Rect, Screen, Theme};

pub(super) fn row(
    music: &Music,
    at: usize,
    top: u32,
    canvas: &mut Canvas,
    fonts: &Fonts,
    theme: Theme,
) {
    let track = &music.tracks[at];
    let chosen = music.current == Some(at) && music.has_player();
    if chosen {
        let back = Rect::new(20, top + 4, 680, ROW - 8);
        canvas.round(back, 32.0, theme.card, theme.card_alpha);
    }
    let cover = Rect::new(40, top + 16, 96, 96);
    art::cover(canvas, cover, &track.title);
    if chosen {
        canvas.round(cover, 16.0, 0, 110);
        let time = if music.heard.playing {
            music.motion.time()
        } else {
            0.0
        };
        art::equaliser(canvas, cover, time, 0x00FF_FFFF);
    }
    let name = fitted(&fonts.semibold, &track.title, 32.0, 500);
    let colour = if chosen { theme.accent } else { theme.text };
    canvas.text(&fonts.semibold, &name, 164, top + 28, 32.0, colour);
    let about = if track.ms > 0 {
        format!("{}  ·  {}  ·  {}", track.folder, track.kind, span(track.ms))
    } else {
        format!("{}  ·  {}", track.folder, track.kind)
    };
    let about = fitted(&fonts.regular, &about, 25.0, 500);
    canvas.text(&fonts.regular, &about, 164, top + 76, 25.0, theme.muted);
}

pub(super) fn mini(music: &Music, canvas: &mut Canvas, fonts: &Fonts, theme: Theme) {
    // Comes up from below the screen.
    let below = ((1.0 - music.motion.mini.at(music.motion.now())) * 180.0) as u32;
    let lower = |area: Rect| Rect::new(area.x, area.y + below, area.width, area.height);
    let card = lower(MINI);
    let (tint, _) = art::colours(&music.heard.title);
    canvas.shadow(card, 36.0, 28, 150);
    // Solid, so that the list does not show through.
    canvas.round(card, 36.0, theme.bottom, 255);
    canvas.round(card, 36.0, tint, 50);
    let cover = lower(Rect::new(40, 1228, 100, 100));
    art::sleeve(canvas, cover, &music.heard.title);
    art::light(canvas, cover, music.motion.time() * 0.25);
    let name = fitted(&fonts.semibold, &music.heard.title, 30.0, 330);
    canvas.text(&fonts.semibold, &name, 162, 1240 + below, 30.0, theme.text);
    let state = if music.heard.playing {
        "Playing"
    } else {
        "Paused"
    };
    canvas.text(&fonts.regular, state, 162, 1284 + below, 24.0, theme.muted);
    art::play_or_pause(
        canvas,
        (548, 1278 + below),
        40,
        music.heard.playing,
        theme.text,
    );
    art::skip(canvas, (644, 1278 + below), 30, true, theme.text);
    let done = music.position() * 600 / music.heard.duration_ms.max(1);
    canvas.round(Rect::new(60, 1340 + below, 600, 4), 2.0, theme.text, 35);
    let done = Rect::new(60, 1340 + below, (done as u32).clamp(4, 600), 4);
    canvas.round(done, 2.0, theme.accent, 255);
    ripple(&music.motion, canvas, MINI);
}

/// A ring spreading from the button last touched, if it is within `area`.
pub(super) fn ripple(motion: &Motions, canvas: &mut Canvas, area: Rect) {
    if let Some((x, y, spread)) = motion.spread()
        && area.contains(x, y)
    {
        let centre = (x as u32, y as u32);
        let alpha = ((1.0 - spread) * 130.0) as u8;
        let radius = 34.0 + spread * 62.0;
        canvas.ring(centre, radius, 3.0 + spread * 4.0, 0xFF_FFFF, alpha);
    }
}

pub(super) fn folder_row(
    folder: &Folder,
    top: u32,
    canvas: &mut Canvas,
    fonts: &Fonts,
    theme: Theme,
) {
    let square = Rect::new(40, top + 16, 96, 96);
    canvas.round(square, 16.0, theme.card, theme.card_alpha);
    canvas.round(Rect::new(62, top + 46, 26, 16), 6.0, theme.accent, 255);
    canvas.round(Rect::new(62, top + 54, 52, 34), 7.0, theme.accent, 255);
    let name = fitted(&fonts.semibold, &folder.name, 32.0, 500);
    canvas.text(&fonts.semibold, &name, 164, top + 28, 32.0, theme.text);
    let count = songs(folder.count);
    canvas.text(&fonts.regular, &count, 164, top + 76, 25.0, theme.muted);
}

pub(super) fn songs(count: usize) -> String {
    match count {
        1 => "1 song".to_owned(),
        count => format!("{count} songs"),
    }
}

pub(super) fn tabs(by_folder: bool, canvas: &mut Canvas, fonts: &Fonts, theme: Theme) {
    canvas.round(TABS, 40.0, theme.card, theme.card_alpha);
    for (label, x, on) in [
        ("Songs", TABS.x, !by_folder),
        ("Folders", FOLDERS_TAB, by_folder),
    ] {
        let half = Rect::new(x + 6, TABS.y + 6, 308, TABS.height - 12);
        if on {
            canvas.round(half, 34.0, theme.accent, 255);
        }
        let colour = if on { theme.on_accent } else { theme.muted };
        let left = half.x + half.width.saturating_sub(fonts.semibold.width(label, 30.0)) / 2;
        canvas.text(&fonts.semibold, label, left, TABS.y + 22, 30.0, colour);
    }
}

pub(super) fn list(music: &Music, screen: &mut Screen) {
    let theme = screen.theme;
    let fonts = screen.fonts;
    let canvas = &mut *screen.canvas;
    canvas.glow((600, 40), 380, theme.warm, 60);
    let folders = music.folders();
    let listed = music.listed();
    let title = match &music.inside {
        Some(folder) => {
            let name = folder
                .file_name()
                .map_or_else(Default::default, |n| n.to_string_lossy());
            canvas.text(&fonts.semibold, "‹", 40, 62, 72.0, theme.accent);
            (fitted(&fonts.semibold, &name, 60.0, 560), 96, 60.0)
        }
        None => ("Music".to_owned(), 40, 72.0),
    };
    canvas.text(&fonts.semibold, &title.0, title.1, 68, title.2, theme.text);
    let count = match &folders {
        Some(folders) if folders.len() == 1 => "1 folder".to_owned(),
        Some(folders) => format!("{} folders", folders.len()),
        None => songs(listed.len()),
    };
    canvas.text(&fonts.regular, &count, 42, 160, 28.0, theme.muted);

    if music.tracks.is_empty() {
        art::cover(canvas, Rect::new(220, 420, 280, 280), "Music");
        centred(
            canvas,
            &fonts.semibold,
            "No music yet",
            752,
            44.0,
            theme.text,
        );
        let hint = "Put music on the SD card";
        centred(canvas, &fonts.regular, hint, 824, 30.0, theme.muted);
        return;
    }
    tabs(music.by_folder, canvas, fonts, theme);
    canvas.round(SHUFFLE_ALL, 50.0, theme.accent, 255);
    art::shuffle(canvas, (248, 358), theme.on_accent);
    canvas.text(
        &fonts.semibold,
        "Shuffle all",
        296,
        338,
        34.0,
        theme.on_accent,
    );

    // The rows are drawn aside and cut to the room there is, so that they slide under its edges.
    let mut rows = canvas.clone();
    let first = (music.scroll.max(0) as u32 / ROW) as usize;
    let offset = music.scroll.max(0) as u32 % ROW;
    let end = bottom(music.has_player());
    let coming = music.motion.list.at(music.motion.now());
    for (place, at) in (first..music.rows()).enumerate() {
        // Each row a little behind the one above.
        let late = (place as f32 * 0.07).min(0.5);
        let in_place = ((coming - late) / (1.0 - late)).clamp(0.0, 1.0);
        let top = LIST_TOP + place as u32 * ROW - offset + ((1.0 - in_place) * 220.0) as u32;
        if top >= end {
            break;
        }
        match &folders {
            Some(folders) => folder_row(&folders[at], top, &mut rows, fonts, theme),
            None => row(music, listed[at], top, &mut rows, fonts, theme),
        }
    }
    canvas.blit(&rows, 0, 0, LIST_TOP, end);
    if music.has_player() {
        mini(music, canvas, fonts, theme);
    }
}
