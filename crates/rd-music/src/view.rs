//! How Music looks, and where on the screen each thing is.

use crate::art::{self, fitted};
use crate::library::Folder;
use crate::player::{Held, Motions, Music};
use rd_sdk::{Canvas, Fonts, HEIGHT, Rect, Screen, Theme, WIDTH};

/// The two ways of listing: all the songs, and by folder.
pub const TABS: Rect = Rect::new(40, 204, 640, 80);
pub const FOLDERS_TAB: u32 = 360;
/// The heading of an opened folder, which leads back.
pub const UP: Rect = Rect::new(20, 48, 680, 144);
pub const SHUFFLE_ALL: Rect = Rect::new(40, 308, 640, 100);
const LIST_TOP: u32 = 432;
const ROW: u32 = 128;
pub const MINI: Rect = Rect::new(20, 1208, 680, 140);
pub const MINI_PLAY: Rect = Rect::new(500, 1230, 96, 96);
pub const MINI_NEXT: Rect = Rect::new(596, 1230, 96, 96);

pub const CLOSE: Rect = Rect::new(20, 24, 112, 112);
const COVER: Rect = Rect::new(80, 156, 560, 560);
pub const SEEK: Rect = Rect::new(56, 894, 608, 12);
pub const SEEK_TOUCH: Rect = Rect::new(24, 858, 672, 84);
pub const SHUFFLE: Rect = Rect::new(36, 1028, 112, 112);
pub const PREVIOUS: Rect = Rect::new(164, 1024, 120, 120);
pub const PLAY: Rect = Rect::new(286, 1010, 148, 148);
pub const NEXT: Rect = Rect::new(436, 1024, 120, 120);
pub const REPEAT: Rect = Rect::new(572, 1028, 112, 112);
pub const VOLUME: Rect = Rect::new(120, 1244, 480, 12);
pub const VOLUME_TOUCH: Rect = Rect::new(56, 1204, 608, 92);

/// Where the list ends: at the small player, if it is there.
fn bottom(player: bool) -> u32 {
    if player { MINI.y - 8 } else { HEIGHT }
}

pub fn most_scroll(count: usize, player: bool) -> i32 {
    let room = bottom(player) - LIST_TOP;
    (count as u32 * ROW).saturating_sub(room) as i32
}

pub fn row_at(x: i32, y: i32, scroll: i32, count: usize) -> Option<usize> {
    if x < 0 || y < LIST_TOP as i32 {
        return None;
    }
    let at = ((y - LIST_TOP as i32 + scroll) / ROW as i32) as usize;
    (at < count).then_some(at)
}

/// How far along a slider `x` is, out of 1000.
pub fn along(slider: Rect, x: i32) -> u32 {
    let from = (x.max(0) as u32).saturating_sub(slider.x).min(slider.width);
    from * 1000 / slider.width
}

/// Minutes and seconds.
fn span(ms: u64) -> String {
    format!("{}:{:02}", ms / 60_000, ms / 1000 % 60)
}

fn centred(canvas: &mut Canvas, font: &rd_sdk::Font, text: &str, y: u32, size: f32, rgb: u32) {
    let x = WIDTH.saturating_sub(font.width(text, size)) / 2;
    canvas.text(font, text, x, y, size, rgb);
}

fn slider(canvas: &mut Canvas, theme: Theme, area: Rect, done: u32, colour: u32, knob: u32) {
    let filled = area.width * done.min(1000) / 1000;
    canvas.round(area, 6.0, theme.text, 40);
    if filled > 0 {
        let part = Rect::new(area.x, area.y, filled.max(area.height), area.height);
        canvas.round(part, 6.0, colour, 255);
    }
    canvas.circle(area.x + filled, area.y + area.height / 2, knob, colour);
}

fn row(music: &Music, at: usize, top: u32, canvas: &mut Canvas, fonts: &Fonts, theme: Theme) {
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

fn mini(music: &Music, canvas: &mut Canvas, fonts: &Fonts, theme: Theme) {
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
fn ripple(motion: &Motions, canvas: &mut Canvas, area: Rect) {
    if let Some((x, y, spread)) = motion.spread()
        && area.contains(x, y)
    {
        let centre = (x as u32, y as u32);
        let alpha = ((1.0 - spread) * 130.0) as u8;
        let radius = 34.0 + spread * 62.0;
        canvas.ring(centre, radius, 3.0 + spread * 4.0, 0xFF_FFFF, alpha);
    }
}

/// The list, with the full screen over as much of it as is up.
pub fn draw(music: &Music, screen: &mut Screen) {
    let raised = music.raised();
    let mut kept = music.slide.0.borrow_mut();
    if raised <= 0.0 || raised >= 1.0 {
        *kept = None;
        if raised >= 1.0 {
            player(music, screen);
        } else {
            list(music, screen);
        }
        return;
    }
    // Drawn once as the slide begins: while it lasts there is only time to move them.
    let (under, over) = kept.get_or_insert_with(|| {
        let theme = screen.theme;
        let fonts = screen.fonts;
        let mut under = screen.canvas.clone();
        let mut over = screen.canvas.clone();
        list(
            music,
            &mut Screen {
                canvas: &mut under,
                fonts,
                theme,
            },
        );
        player(
            music,
            &mut Screen {
                canvas: &mut over,
                fonts,
                theme,
            },
        );
        (under, over)
    });
    screen.canvas.clone_from(under);
    let top = ((1.0 - raised) * HEIGHT as f32) as i32;
    screen.canvas.blit(over, 0, top, 0, HEIGHT);
}

fn folder_row(folder: &Folder, top: u32, canvas: &mut Canvas, fonts: &Fonts, theme: Theme) {
    let square = Rect::new(40, top + 16, 96, 96);
    canvas.round(square, 16.0, theme.card, theme.card_alpha);
    canvas.round(Rect::new(62, top + 46, 26, 16), 6.0, theme.accent, 255);
    canvas.round(Rect::new(62, top + 54, 52, 34), 7.0, theme.accent, 255);
    let name = fitted(&fonts.semibold, &folder.name, 32.0, 500);
    canvas.text(&fonts.semibold, &name, 164, top + 28, 32.0, theme.text);
    let count = songs(folder.count);
    canvas.text(&fonts.regular, &count, 164, top + 76, 25.0, theme.muted);
}

fn songs(count: usize) -> String {
    match count {
        1 => "1 song".to_owned(),
        count => format!("{count} songs"),
    }
}

fn tabs(by_folder: bool, canvas: &mut Canvas, fonts: &Fonts, theme: Theme) {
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

fn list(music: &Music, screen: &mut Screen) {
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

/// What the standing parts of the full screen depend on.
#[derive(Clone, PartialEq)]
pub struct Look {
    title: String,
    folder: String,
    refused: bool,
    /// How wide the cover is, if it is at rest and so part of the picture.
    cover: Option<u32>,
    theme: Theme,
}

/// The square the cover takes when `side` pixels wide.
fn square(side: u32) -> Rect {
    let in_from = (COVER.width - side) / 2;
    Rect::new(COVER.x + in_from, COVER.y + in_from, side, side)
}

fn cover_at(side: u32, canvas: &mut Canvas, title: &str) {
    let area = square(side);
    canvas.shadow(area, side as f32 * 0.16, 56, 170);
    art::sleeve(canvas, area, title);
}

/// The wallpaper, names and, at rest, the cover: what stays as it is from picture to picture.
fn backdrop(look: &Look, canvas: &mut Canvas, fonts: &Fonts) {
    let theme = look.theme;
    let (tint, shade) = art::colours(&look.title);
    canvas.glow((360, 360), 640, tint, 110);
    canvas.glow((720, 960), 400, shade, 110);

    canvas.circle(76, 80, 40, shade);
    art::down(canvas, (76, 80), 0x00FF_FFFF);
    centred(
        canvas,
        &fonts.semibold,
        "NOW PLAYING",
        68,
        24.0,
        theme.muted,
    );

    if let Some(side) = look.cover {
        cover_at(side, canvas, &look.title);
    }

    let title = if look.refused {
        "Cannot play this file".to_owned()
    } else {
        fitted(&fonts.semibold, &look.title, 48.0, SEEK.width)
    };
    canvas.text(&fonts.semibold, &title, SEEK.x, 752, 48.0, theme.text);
    canvas.text(&fonts.regular, &look.folder, SEEK.x, 820, 30.0, theme.muted);
}

fn player(music: &Music, screen: &mut Screen) {
    let theme = screen.theme;
    let fonts = screen.fonts;
    let canvas = &mut *screen.canvas;
    let heard = &music.heard;
    let now = music.motion.now();

    // Paused, the cover steps back; a new song's grows into place.
    let grown = music.motion.grown.at(now);
    let arrived = music.motion.arrived.at(now);
    let side = 496.0 + 64.0 * grown - 130.0 * (1.0 - arrived);
    let side = (side.max(200.0) as u32).min(COVER.width) / 2 * 2;
    let resting = !music.motion.grown.moving(now) && !music.motion.arrived.moving(now);
    let look = Look {
        title: heard.title.clone(),
        folder: music
            .current
            .and_then(|at| music.tracks.get(at))
            .map_or_else(String::new, |t| t.folder.clone()),
        refused: music.refused,
        cover: resting.then_some(side),
        theme,
    };
    let mut kept = music.backdrop.0.borrow_mut();
    match &*kept {
        Some((drawn, picture)) if *drawn == look => canvas.clone_from(picture),
        _ => {
            backdrop(&look, canvas, fonts);
            *kept = Some((look, canvas.clone()));
        }
    }
    drop(kept);
    if !resting {
        cover_at(side, canvas, &heard.title);
    }
    // The light goes round while the song plays.
    let turn = if heard.playing {
        music.motion.time() * 0.12
    } else {
        0.0
    };
    art::light(canvas, square(side), turn);
    let (tint, _) = art::colours(&heard.title);

    let (done, position) = match music.held {
        Some(Held::Seek(at)) => (at, heard.duration_ms * u64::from(at) / 1000),
        _ => {
            let position = music.position();
            let at = position * 1000 / heard.duration_ms.max(1);
            (at as u32, position)
        }
    };
    let knob = if matches!(music.held, Some(Held::Seek(_))) {
        24
    } else {
        15
    };
    slider(canvas, theme, SEEK, done, theme.accent, knob);
    let times = [span(position), span(heard.duration_ms)];
    canvas.text(&fonts.regular, &times[0], SEEK.x, 932, 25.0, theme.muted);
    let x = SEEK.x + SEEK.width - fonts.regular.width(&times[1], 25.0);
    canvas.text(&fonts.regular, &times[1], x, 932, 25.0, theme.muted);

    let lit = |on: bool| if on { theme.accent } else { theme.muted };
    art::shuffle(canvas, (92, 1084), lit(music.shuffle));
    art::repeat(canvas, (628, 1084), lit(music.repeat));
    for (on, x) in [(music.shuffle, 92), (music.repeat, 628)] {
        if on {
            canvas.circle(x, 1128, 5, theme.accent);
        }
    }
    art::skip(canvas, (224, 1084), 48, false, theme.text);
    art::skip(canvas, (496, 1084), 48, true, theme.text);
    // The glow behind the button breathes with the music.
    let breath = if heard.playing {
        (music.motion.time() * 2.4).sin() * 0.5 + 0.5
    } else {
        0.0
    };
    canvas.glow((360, 1084), 112 + (breath * 34.0) as u32, tint, 130);
    canvas.circle(360, 1084, 74, 0x00FF_FFFF);
    art::play_or_pause(canvas, (360, 1084), 56, heard.playing, 0x0016_1220);

    // A small and a large speaker stand at the ends of the volume.
    for (x, waves) in [(70, 1), (640, 2)] {
        canvas.round(Rect::new(x, 1241, 10, 18), 2.0, theme.muted, 255);
        for step in 0..12 {
            let cone = Rect::new(x + 8 + step, 1244 - step, 1, 12 + step * 2);
            canvas.fill(cone, theme.muted);
        }
        for wave in 0..waves {
            let radius = 10.0 + wave as f32 * 8.0;
            canvas.comet((x + 20, 1250), radius, 2.0, 0.14, 0.32, theme.muted);
        }
    }
    let (volume, knob) = match music.held {
        Some(Held::Volume(volume)) => (volume, 22),
        _ => (heard.volume, 13),
    };
    slider(
        canvas,
        theme,
        VOLUME,
        u32::from(volume) * 10,
        theme.text,
        knob,
    );
    ripple(&music.motion, canvas, Rect::new(0, 960, WIDTH, 240));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_touch_finds_its_row_and_its_place_on_a_slider() {
        assert_eq!(row_at(100, 440, 0, 3), Some(0));
        assert_eq!(row_at(100, 440, 128, 3), Some(1));
        assert_eq!(row_at(100, 400, 0, 3), None);
        assert_eq!(row_at(100, 1000, 0, 3), None);
        assert_eq!(along(SEEK, 0), 0);
        assert_eq!(along(SEEK, 360), 500);
        assert_eq!(along(SEEK, 9999), 1000);
        assert_eq!(most_scroll(3, false), 0);
        assert!(most_scroll(20, true) > most_scroll(20, false));
    }
}
