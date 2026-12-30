//! The full screen of the song playing.

use super::*;
use crate::art::{self, fitted};
use crate::player::{Held, Music};
use crate::view::list;
use rd_sdk::{Canvas, Fonts, Picture, Rect, Screen, Theme, across, sized, sizedf, slider_on};
use std::rc::Rc;

/// What the standing parts of the full screen depend on.
#[derive(Clone, PartialEq)]
pub struct Look {
    pub(super) title: String,
    /// The file's own cover art.
    own: Option<Rc<Picture>>,
    pub(super) folder: String,
    pub(super) refused: bool,
    /// How wide the cover is, if it is at rest and so part of the picture.
    pub(super) cover: Option<u32>,
    pub(super) theme: Theme,
}

/// The square the cover takes when `side` pixels wide.
pub(super) fn square(side: u32) -> Rect {
    let in_from = (cover_area().width - side) / 2;
    Rect::new(
        cover_area().x + in_from,
        cover_area().y + in_from,
        side,
        side,
    )
}

pub(super) fn cover_at(side: u32, canvas: &mut Canvas, title: &str, own: Option<&Picture>) {
    let area = square(side);
    canvas.shadow(area, side as f32 * 0.16, sized(56), 170);
    match own {
        Some(picture) => art::framed(canvas, area, picture),
        None => art::sleeve(canvas, area, title),
    }
}

/// The wallpaper, names and, at rest, the cover: what stays as it is from picture to picture.
pub(super) fn backdrop(look: &Look, canvas: &mut Canvas, fonts: &Fonts) {
    let theme = look.theme;
    let (tint, shade) = art::colours(&look.title);
    canvas.glow(
        (across(360) as i32, sized(360) as i32),
        sized(640),
        tint,
        110,
    );
    canvas.glow(
        (across(720) as i32, sized(960) as i32),
        sized(400),
        shade,
        110,
    );

    canvas.circle(across(76), sized(96), sized(40), shade);
    art::down(canvas, (across(76), sized(96)), 0x00FF_FFFF);
    centred(
        canvas,
        &fonts.semibold,
        "NOW PLAYING",
        sized(84),
        sizedf(24.0),
        theme.muted,
    );

    if let Some(side) = look.cover {
        cover_at(side, canvas, &look.title, look.own.as_deref());
    }

    let title = if look.refused {
        "Cannot play this file".to_owned()
    } else {
        fitted(
            &fonts.semibold,
            &look.title,
            sizedf(48.0),
            seek_area().width,
        )
    };
    canvas.text(
        &fonts.semibold,
        &title,
        seek_area().x,
        sized(752),
        sizedf(48.0),
        theme.text,
    );
    canvas.text(
        &fonts.regular,
        &look.folder,
        seek_area().x,
        sized(820),
        sizedf(30.0),
        theme.muted,
    );
}

pub(super) fn player(music: &Music, screen: &mut Screen) {
    let theme = screen.theme;
    let fonts = screen.fonts;
    let canvas = &mut *screen.canvas;
    let heard = &music.heard;
    let now = music.motion.now();

    // Paused, the cover steps back; a new song's grows into place.
    let grown = music.motion.grown.at(now);
    let arrived = music.motion.arrived.at(now);
    let side = sizedf(496.0 + 64.0 * grown - 130.0 * (1.0 - arrived));
    let side = (side.max(sizedf(200.0)) as u32).min(cover_area().width) / 2 * 2;
    let resting = !music.motion.grown.moving(now) && !music.motion.arrived.moving(now);
    let own = music.current.and_then(|at| music.cover_of(at)).cloned();
    let look_own = own.clone();
    let look = Look {
        own,
        title: heard.title.clone(),
        folder: music
            .current
            .and_then(|at| music.tracks.get(at))
            .map_or_else(String::new, |t| list::by(t).to_owned()),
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
        cover_at(side, canvas, &heard.title, look_own.as_deref());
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
        sized(24)
    } else {
        sized(15)
    };
    slider_on(canvas, fonts, theme, seek_area(), done, theme.accent, knob);
    let times = [span(position), span(heard.duration_ms)];
    canvas.text(
        &fonts.regular,
        &times[0],
        seek_area().x,
        sized(932),
        sizedf(25.0),
        theme.muted,
    );
    let x = seek_area().x + seek_area().width - fonts.regular.width(&times[1], sizedf(25.0));
    canvas.text(
        &fonts.regular,
        &times[1],
        x,
        sized(932),
        sizedf(25.0),
        theme.muted,
    );

    let lit = |on: bool| if on { theme.accent } else { theme.muted };
    art::shuffle(canvas, (across(92), sized(1084)), lit(music.shuffle));
    art::repeat(canvas, (across(628), sized(1084)), lit(music.repeat));
    for (on, x) in [(music.shuffle, 92), (music.repeat, 628)] {
        if on {
            canvas.circle(across(x), sized(1128), sized(5), theme.accent);
        }
    }
    art::skip(
        canvas,
        (across(224), sized(1084)),
        sized(48),
        false,
        theme.text,
    );
    art::skip(
        canvas,
        (across(496), sized(1084)),
        sized(48),
        true,
        theme.text,
    );
    // The glow behind the button breathes with the music.
    let breath = if heard.playing {
        (music.motion.time() * 2.4).sin() * 0.5 + 0.5
    } else {
        0.0
    };
    canvas.glow(
        (across(360) as i32, sized(1084) as i32),
        sized(112) + (breath * sizedf(34.0)) as u32,
        tint,
        130,
    );
    canvas.circle(across(360), sized(1084), sized(74), 0x00FF_FFFF);
    art::play_or_pause(
        canvas,
        (across(360), sized(1084)),
        sized(56),
        heard.playing,
        0x0016_1220,
    );

    // A small and a large speaker stand at the ends of the volume.
    for (x, waves) in [(70, 1), (640, 2)] {
        let x = across(x);
        canvas.round(
            Rect::new(x, sized(1241), sized(10), sized(18)),
            sizedf(2.0),
            theme.muted,
            255,
        );
        for step in 0..sized(12) {
            let left = x + sized(8) + step;
            let cone = Rect::new(left, sized(1244) - step, 1, sized(12) + step * 2);
            canvas.fill(cone, theme.muted);
        }
        for wave in 0..waves {
            let radius = sizedf(10.0 + wave as f32 * 8.0);
            canvas.comet(
                (x + sized(20), sized(1250)),
                radius,
                sizedf(2.0),
                0.14,
                0.32,
                theme.muted,
            );
        }
    }
    let (volume, knob) = match music.held {
        Some(Held::Volume(volume)) => (volume, sized(22)),
        _ => (heard.volume, sized(13)),
    };
    slider_on(
        canvas,
        fonts,
        theme,
        volume_area(),
        u32::from(volume) * 10,
        theme.text,
        knob,
    );
    ripple(
        &music.motion,
        canvas,
        Rect::new(0, sized(960), rd_sdk::area().width, sized(240)),
    );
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
        assert_eq!(along(seek_area(), 0), 0);
        assert_eq!(along(seek_area(), 360), 500);
        assert_eq!(along(seek_area(), 9999), 1000);
        assert_eq!(most_scroll(3, false), 0);
        assert!(most_scroll(20, true) > most_scroll(20, false));
    }
}
