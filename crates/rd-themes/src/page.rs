//! The choices: where each is, how it looks and what choosing it gives. Every preview is drawn
//! in the look it offers, by the code that draws the real thing.

use rd_interfaces::device::{sized, sizedf};
use rd_ui::icons::{AppIcon, Glyph, Pack};
use rd_ui::theme::{HomeStyle, Theme};
use rd_ui::{Canvas, Fonts, Rect, across, centred, rect, screen_size};

/// The window's height: the screen above the Home bar.
pub fn page_height() -> u32 {
    screen_size().1 - rd_interfaces::window::bar_height()
}

/// Ready-made themes: colours, icons and home screen together.
const PRESETS: [(&str, bool, Pack, HomeStyle); 4] = [
    ("Midnight", false, Pack::Orbit, HomeStyle::Ribbon),
    ("Daylight", true, Pack::Orbit, HomeStyle::Horizon),
    ("Neon", false, Pack::Comet, HomeStyle::Dial),
    ("Paper", true, Pack::Mono, HomeStyle::Split),
];

const SAMPLES: [Glyph; 4] = [Glyph::Phone, Glyph::Messages, Glyph::Camera, Glyph::Music];

fn preset_card(index: u32) -> Rect {
    rect(24 + index % 2 * 342, 176 + index / 2 * 162, 330, 150)
}

fn mode_button(index: u32) -> Rect {
    rect(24 + index * 342, 546, 330, 80)
}

fn pack_card(index: u32) -> Rect {
    rect(24 + index % 2 * 342, 686 + index / 2 * 140, 330, 128)
}

fn style_card(index: u32) -> Rect {
    rect(24 + index % 3 * 228, 1016 + index / 3 * 172, 216, 160)
}

/// Every area that can be chosen, with the look it gives when `now` is in force.
pub fn choices(now: Theme) -> Vec<(Rect, Theme)> {
    let presets = (0..).zip(PRESETS).map(|(i, (_, light, pack, style))| {
        (preset_card(i), Theme::new(light, pack).with_style(style))
    });
    let modes = [false, true]
        .into_iter()
        .zip(0..)
        .map(move |(light, i)| (mode_button(i), now.with_light(light)));
    let packs = (0..).zip(Pack::ALL).map(move |(i, &pack)| {
        let look = Theme::new(now.is_light(), pack).with_style(now.style);
        (pack_card(i), look)
    });
    let styles = (0..)
        .zip(HomeStyle::ALL)
        .map(move |(i, &style)| (style_card(i), now.with_style(style)));
    presets.chain(modes).chain(packs).chain(styles).collect()
}

/// The buttons under a preview.
pub fn cancel() -> Rect {
    rect(24, 1244, 328, 96)
}
pub fn apply() -> Rect {
    rect(368, 1244, 328, 96)
}

/// The home screen a look would give, small, with the choice to take it. `home` is that screen
/// at full size, drawn in the look offered.
pub fn draw_preview(canvas: &mut Canvas, fonts: &Fonts, look: Theme, home: &Canvas) {
    canvas.gradient(look.top, look.bottom);
    centred(
        canvas,
        &fonts.semibold,
        "Preview",
        screen_size().0 / 2,
        sized(56),
        sizedf(42.0),
        look.text,
    );
    let small = home.shrunk(sized(540), sized(1080));
    let left = screen_size().0.saturating_sub(sized(540)) / 2;
    let frame = Rect::new(left, sized(140), sized(540), sized(1080));
    canvas.shadow(frame, sizedf(8.0), sized(24), 120);
    canvas.blit(&small, left, sized(140) as i32, 0, page_height());
    for (area, label, fill, alpha, ink) in [
        (cancel(), "Cancel", look.card, look.card_alpha, look.text),
        (apply(), "Apply", look.accent, 255, look.on_accent),
    ] {
        canvas.round(area, sizedf(48.0), fill, alpha);
        let x = area.x + area.width / 2;
        centred(
            canvas,
            &fonts.semibold,
            label,
            x,
            area.y + sized(30),
            sizedf(32.0),
            ink,
        );
    }
}

/// A rounded panel, ringed with the accent if chosen.
fn panel(canvas: &mut Canvas, now: Theme, area: Rect, fill: u32, chosen: bool) {
    let (ring, width) = if chosen {
        (now.accent, sized(4))
    } else {
        (now.muted, sized(1))
    };
    canvas.round(area, sizedf(32.0), ring, if chosen { 255 } else { 90 });
    let inner = Rect::new(
        area.x + width,
        area.y + width,
        area.width - 2 * width,
        area.height - 2 * width,
    );
    canvas.round(inner, sizedf(32.0) - width as f32, fill, 255);
}

fn sample(
    canvas: &mut Canvas,
    fonts: &Fonts,
    look: &Theme,
    glyph: Glyph,
    at: (u32, u32),
    side: u32,
) {
    let icon = AppIcon::of("", glyph.name());
    let area = Rect::new(at.0, at.1, side, side);
    canvas.app_icon(fonts, look, icon, "", area);
}

/// A small sketch of where a home style puts things.
fn sketch(canvas: &mut Canvas, look: &Theme, style: HomeStyle, area: Rect) {
    let (x, y) = (area.x + area.width / 2, area.y + sized(62));
    match style {
        HomeStyle::Ribbon => {
            canvas.ring((x, y), sizedf(40.0), sizedf(1.0), look.muted, 90);
            canvas.comet((x, y), sizedf(40.0), sizedf(3.0), 0.81, 0.5, look.accent);
        }
        HomeStyle::Horizon => {
            canvas.circle(x, y, sized(36), look.muted);
            canvas.circle(x, y, sized(34), look.top);
            canvas.comet((x, y), sizedf(46.0), sizedf(3.0), 0.86, 0.45, look.accent);
        }
        HomeStyle::Monogram => {
            canvas.comet((x, y), sizedf(40.0), sizedf(3.0), 0.9, 0.6, look.accent);
            canvas.circle(x, y, sized(14), look.text);
        }
        HomeStyle::Split => {
            canvas.round(
                Rect::new(x - sized(76), y - sized(24), sized(70), sized(20)),
                sizedf(6.0),
                look.text,
                255,
            );
            canvas.comet(
                (x + sized(40), y - sized(6)),
                sizedf(32.0),
                sizedf(3.0),
                0.1,
                0.6,
                look.accent,
            );
            for left in [x - sized(76), x + sized(6)] {
                canvas.round(
                    Rect::new(left, y + sized(18), sized(70), sized(28)),
                    sizedf(8.0),
                    look.muted,
                    110,
                );
            }
        }
        HomeStyle::Dial => {
            for tick in 0u8..12 {
                let (sin, cos) = (f32::from(tick) / 12.0 * std::f32::consts::TAU).sin_cos();
                let at = |from: u32, by: f32| (from as f32 + by * sizedf(42.0)) as u32;
                canvas.circle(at(x, sin), at(y, -cos), sized(2), look.muted);
            }
            canvas.comet((x, y), sizedf(32.0), sizedf(3.0), 0.2, 0.5, look.accent);
        }
    }
}

pub fn draw(canvas: &mut Canvas, fonts: &Fonts, now: Theme) {
    canvas.gradient(now.top, now.bottom);
    canvas.text(
        &fonts.semibold,
        "Themes",
        across(40),
        sized(48),
        sizedf(56.0),
        now.text,
    );
    let headings = [
        ("Ready-made", 134),
        ("Colours", 506),
        ("Icon pack", 646),
        ("Home style", 976),
    ];
    for (title, y) in headings {
        canvas.text(
            &fonts.semibold,
            title,
            across(40),
            sized(y),
            sizedf(26.0),
            now.accent,
        );
    }
    for (index, (name, light, pack, style)) in (0..).zip(PRESETS) {
        let look = Theme::new(light, pack).with_style(style);
        let area = preset_card(index);
        panel(canvas, now, area, look.top, look == now);
        for (column, &glyph) in (0..).zip(&SAMPLES[..3]) {
            let at = (area.x + sized(45) + column * sized(88), area.y + sized(20));
            sample(canvas, fonts, &look, glyph, at, sized(64));
        }
        let middle = area.x + area.width / 2;
        let (font, y) = (&fonts.semibold, area.y + sized(100));
        centred(canvas, font, name, middle, y, sizedf(28.0), look.text);
    }
    for (index, (label, light)) in (0..).zip([("Dark", false), ("Light", true)]) {
        let area = mode_button(index);
        let look = now.with_light(light);
        panel(canvas, now, area, look.top, light == now.is_light());
        let middle = area.x + area.width / 2;
        centred(
            canvas,
            &fonts.semibold,
            label,
            middle,
            area.y + sized(22),
            sizedf(30.0),
            look.text,
        );
    }
    for (index, &pack) in (0..).zip(Pack::ALL) {
        let area = pack_card(index);
        panel(canvas, now, area, now.top, pack == now.pack);
        let look = Theme::new(now.is_light(), pack);
        let middle = area.x + area.width / 2;
        for (column, &glyph) in (0..).zip(&SAMPLES[..3]) {
            let at = (area.x + sized(57) + column * sized(76), area.y + sized(12));
            sample(canvas, fonts, &look, glyph, at, sized(64));
        }
        centred(
            canvas,
            &fonts.semibold,
            pack.title(),
            middle,
            area.y + sized(86),
            sizedf(26.0),
            now.text,
        );
    }
    for (index, &style) in (0..).zip(HomeStyle::ALL) {
        let area = style_card(index);
        panel(canvas, now, area, now.top, style == now.style);
        sketch(canvas, &now, style, area);
        let middle = area.x + area.width / 2;
        centred(
            canvas,
            &fonts.semibold,
            style.title(),
            middle,
            area.y + sized(120),
            sizedf(24.0),
            now.text,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rd_ui::theme::DARK;

    #[test]
    fn choosing_one_part_keeps_the_others() {
        let now = Theme::new(true, Pack::Line);
        let at = |x, y| {
            let found = choices(now).into_iter().find(|(a, _)| a.contains(x, y));
            found.map(|(_, look)| look)
        };
        assert_eq!(at(100, 250), Some(DARK));
        assert_eq!(at(100, 580), Some(Theme::new(false, Pack::Line)));
        assert_eq!(at(100, 850), Some(Theme::new(true, Pack::Mono)));
        assert_eq!(at(360, 1096), Some(now.with_style(HomeStyle::Horizon)));
        assert_eq!(at(100, 100), None);
        assert!(
            choices(now)
                .iter()
                .all(|(a, _)| a.y + a.height <= page_height())
        );
    }
}
