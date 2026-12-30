//! The songs and folders, and the small player under them.

use super::*;
use crate::art::{self, fitted};
use crate::library::{Folder, Track};
use crate::player::{Motions, Music};
use rd_sdk::{Canvas, Fonts, Rect, Screen, Theme, across, rect, sized, sizedf};

/// Who made a track, or where it is for one that does not say.
pub(super) fn by(track: &Track) -> &str {
    if track.artist.is_empty() {
        &track.folder
    } else {
        &track.artist
    }
}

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
        let back = Rect::new(
            across(20),
            top + sized(4),
            sized(680),
            row_height() - sized(8),
        );
        canvas.round(back, sizedf(32.0), theme.card, theme.card_alpha);
    }
    let cover = Rect::new(across(40), top + sized(16), sized(96), sized(96));
    let own = music.cover_of(at).map(|c| &**c);
    art::cover(canvas, cover, &track.title, own);
    if chosen {
        canvas.round(cover, sizedf(16.0), 0, 110);
        let time = if music.heard.playing {
            music.motion.time()
        } else {
            0.0
        };
        art::equaliser(canvas, cover, time, 0x00FF_FFFF);
    }
    let name = fitted(&fonts.semibold, &track.title, sizedf(32.0), sized(500));
    let colour = if chosen { theme.accent } else { theme.text };
    canvas.text(
        &fonts.semibold,
        &name,
        across(164),
        top + sized(28),
        sizedf(32.0),
        colour,
    );
    let by = by(track);
    let about = if track.ms > 0 {
        format!("{}  ·  {}  ·  {}", by, track.kind, span(track.ms))
    } else {
        format!("{}  ·  {}", by, track.kind)
    };
    let about = fitted(&fonts.regular, &about, sizedf(25.0), sized(500));
    canvas.text(
        &fonts.regular,
        &about,
        across(164),
        top + sized(76),
        sizedf(25.0),
        theme.muted,
    );
}

pub(super) fn mini(music: &Music, canvas: &mut Canvas, fonts: &Fonts, theme: Theme) {
    // Comes up from below the screen.
    let below = ((1.0 - music.motion.mini.at(music.motion.now())) * sizedf(180.0)) as u32;
    let lower = |area: Rect| Rect::new(area.x, area.y + below, area.width, area.height);
    let card = lower(mini_area());
    let (tint, _) = art::colours(&music.heard.title);
    canvas.shadow(card, sizedf(36.0), sized(28), 150);
    // Solid, so that the list does not show through.
    canvas.round(card, sizedf(36.0), theme.bottom, 255);
    canvas.round(card, sizedf(36.0), tint, 50);
    let cover = lower(rect(40, 1228, 100, 100));
    match music.current.and_then(|at| music.cover_of(at)) {
        Some(picture) => art::framed(canvas, cover, picture),
        None => {
            art::sleeve(canvas, cover, &music.heard.title);
            art::light(canvas, cover, music.motion.time() * 0.25);
        }
    }
    let name = fitted(
        &fonts.semibold,
        &music.heard.title,
        sizedf(30.0),
        sized(330),
    );
    canvas.text(
        &fonts.semibold,
        &name,
        across(162),
        sized(1240) + below,
        sizedf(30.0),
        theme.text,
    );
    let state = if music.heard.playing {
        "Playing"
    } else {
        "Paused"
    };
    canvas.text(
        &fonts.regular,
        state,
        across(162),
        sized(1284) + below,
        sizedf(24.0),
        theme.muted,
    );
    art::play_or_pause(
        canvas,
        (across(548), sized(1278) + below),
        sized(40),
        music.heard.playing,
        theme.text,
    );
    art::skip(
        canvas,
        (across(644), sized(1278) + below),
        sized(30),
        true,
        theme.text,
    );
    let done = music.position() * u64::from(sized(600)) / music.heard.duration_ms.max(1);
    canvas.round(
        Rect::new(across(60), sized(1340) + below, sized(600), sized(4)),
        sizedf(2.0),
        theme.text,
        35,
    );
    let done = Rect::new(
        across(60),
        sized(1340) + below,
        (done as u32).clamp(sized(4), sized(600)),
        sized(4),
    );
    canvas.round(done, sizedf(2.0), theme.accent, 255);
    ripple(&music.motion, canvas, mini_area());
}

/// A ring spreading from the button last touched, if it is within `area`.
pub(super) fn ripple(motion: &Motions, canvas: &mut Canvas, area: Rect) {
    if let Some((x, y, spread)) = motion.spread()
        && area.contains(x, y)
    {
        let centre = (x as u32, y as u32);
        let alpha = ((1.0 - spread) * 130.0) as u8;
        let radius = sizedf(34.0 + spread * 62.0);
        canvas.ring(centre, radius, sizedf(3.0 + spread * 4.0), 0xFF_FFFF, alpha);
    }
}

pub(super) fn folder_row(
    folder: &Folder,
    top: u32,
    canvas: &mut Canvas,
    fonts: &Fonts,
    theme: Theme,
) {
    let square = Rect::new(across(40), top + sized(16), sized(96), sized(96));
    canvas.round(square, sizedf(16.0), theme.card, theme.card_alpha);
    canvas.round(
        Rect::new(across(62), top + sized(46), sized(26), sized(16)),
        sizedf(6.0),
        theme.accent,
        255,
    );
    canvas.round(
        Rect::new(across(62), top + sized(54), sized(52), sized(34)),
        sizedf(7.0),
        theme.accent,
        255,
    );
    let name = fitted(&fonts.semibold, &folder.name, sizedf(32.0), sized(500));
    canvas.text(
        &fonts.semibold,
        &name,
        across(164),
        top + sized(28),
        sizedf(32.0),
        theme.text,
    );
    let count = songs(folder.count);
    canvas.text(
        &fonts.regular,
        &count,
        across(164),
        top + sized(76),
        sizedf(25.0),
        theme.muted,
    );
}

pub(super) fn songs(count: usize) -> String {
    match count {
        1 => "1 song".to_owned(),
        count => format!("{count} songs"),
    }
}

pub(super) fn tabs(by_folder: bool, canvas: &mut Canvas, fonts: &Fonts, theme: Theme) {
    canvas.round(tabs_area(), sizedf(40.0), theme.card, theme.card_alpha);
    for (label, x, on) in [
        ("Songs", tabs_area().x, !by_folder),
        ("Folders", folders_tab(), by_folder),
    ] {
        let half = Rect::new(
            x + sized(6),
            tabs_area().y + sized(6),
            sized(308),
            tabs_area().height - sized(12),
        );
        if on {
            canvas.round(half, sizedf(34.0), theme.accent, 255);
        }
        let colour = if on { theme.on_accent } else { theme.muted };
        let left = half.x
            + half
                .width
                .saturating_sub(fonts.semibold.width(label, sizedf(30.0)))
                / 2;
        canvas.text(
            &fonts.semibold,
            label,
            left,
            tabs_area().y + sized(22),
            sizedf(30.0),
            colour,
        );
    }
}

pub(super) fn list(music: &Music, screen: &mut Screen) {
    let theme = screen.theme;
    let fonts = screen.fonts;
    let canvas = &mut *screen.canvas;
    canvas.glow(
        (across(600) as i32, sized(40) as i32),
        sized(380),
        theme.warm,
        60,
    );
    let folders = music.folders();
    let listed = music.listed();
    let title = match &music.inside {
        Some(folder) => {
            let name = folder
                .file_name()
                .map_or_else(Default::default, |n| n.to_string_lossy());
            canvas.text(
                &fonts.semibold,
                "‹",
                across(40),
                sized(62),
                sizedf(72.0),
                theme.accent,
            );
            (
                fitted(&fonts.semibold, &name, sizedf(60.0), sized(560)),
                96,
                60.0,
            )
        }
        None => ("Music".to_owned(), 40, 72.0),
    };
    canvas.text(
        &fonts.semibold,
        &title.0,
        across(title.1),
        sized(68),
        sizedf(title.2),
        theme.text,
    );
    let count = match &folders {
        Some(folders) if folders.len() == 1 => "1 folder".to_owned(),
        Some(folders) => format!("{} folders", folders.len()),
        None => songs(listed.len()),
    };
    canvas.text(
        &fonts.regular,
        &count,
        across(42),
        sized(160),
        sizedf(28.0),
        theme.muted,
    );

    if music.tracks.is_empty() {
        art::cover(canvas, rect(220, 420, 280, 280), "Music", None);
        centred(
            canvas,
            &fonts.semibold,
            "No music yet",
            sized(752),
            sizedf(44.0),
            theme.text,
        );
        let hint = "Put music on the SD card";
        centred(
            canvas,
            &fonts.regular,
            hint,
            sized(824),
            sizedf(30.0),
            theme.muted,
        );
        return;
    }
    tabs(music.by_folder, canvas, fonts, theme);
    canvas.round(shuffle_all_area(), sizedf(50.0), theme.accent, 255);
    art::shuffle(canvas, (across(248), sized(358)), theme.on_accent);
    canvas.text(
        &fonts.semibold,
        "Shuffle all",
        across(296),
        sized(338),
        sizedf(34.0),
        theme.on_accent,
    );

    // The rows are drawn aside and cut to the room there is, so that they slide under its edges.
    let mut rows = canvas.clone();
    let first = (music.scroll.max(0) as u32 / row_height()) as usize;
    let offset = music.scroll.max(0) as u32 % row_height();
    let end = bottom(music.has_player());
    let coming = music.motion.list.at(music.motion.now());
    for (place, at) in (first..music.rows()).enumerate() {
        // Each row a little behind the one above.
        let late = (place as f32 * 0.07).min(0.5);
        let in_place = ((coming - late) / (1.0 - late)).clamp(0.0, 1.0);
        let top = list_top() + place as u32 * row_height() - offset
            + ((1.0 - in_place) * sizedf(220.0)) as u32;
        if top >= end {
            break;
        }
        match &folders {
            Some(folders) => folder_row(&folders[at], top, &mut rows, fonts, theme),
            None => row(music, listed[at], top, &mut rows, fonts, theme),
        }
    }
    canvas.blit(&rows, 0, 0, list_top(), end);
    if music.has_player() {
        mini(music, canvas, fonts, theme);
    }
}
