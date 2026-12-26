//! The choices: where each is, how it looks and what choosing it gives. Every preview is drawn
//! in the look it offers, by the code that draws the real thing.

use rd_ui::icons::{AppIcon, Glyph, Pack};
use rd_ui::theme::Theme;
use rd_ui::{Canvas, Fonts, Rect, SCREEN, centred};

/// The window's height: the screen above the Home bar.
pub const HEIGHT: u32 = SCREEN.1 - rd_interfaces::window::BAR_HEIGHT;

/// Ready-made themes, each a choice of colours and icons.
const PRESETS: [(&str, bool, Pack); 4] = [
    ("Midnight", false, Pack::Orbit),
    ("Daylight", true, Pack::Orbit),
    ("Neon", false, Pack::Line),
    ("Paper", true, Pack::Mono),
];

const SAMPLES: [Glyph; 4] = [Glyph::Phone, Glyph::Messages, Glyph::Camera, Glyph::Music];

const fn preset_card(index: u32) -> Rect {
    Rect::new(24 + index % 2 * 342, 190 + index / 2 * 196, 330, 180)
}

const fn mode_button(index: u32) -> Rect {
    Rect::new(24 + index * 342, 640, 330, 96)
}

const fn pack_row(index: u32) -> Rect {
    Rect::new(24, 820 + index * 150, 672, 134)
}

/// Every area that can be chosen, with the look it gives when `now` is in force.
pub fn choices(now: Theme) -> Vec<(Rect, Theme)> {
    let presets = (0..)
        .zip(PRESETS)
        .map(|(i, (_, light, pack))| (preset_card(i), Theme::new(light, pack)));
    let modes = [false, true]
        .into_iter()
        .zip(0..)
        .map(move |(light, i)| (mode_button(i), Theme::new(light, now.pack)));
    let packs = (0..)
        .zip(Pack::ALL)
        .map(move |(i, &pack)| (pack_row(i), Theme::new(now.is_light(), pack)));
    presets.chain(modes).chain(packs).collect()
}

/// A rounded panel, ringed with the accent if chosen.
fn panel(canvas: &mut Canvas, now: Theme, area: Rect, fill: u32, chosen: bool) {
    let (ring, width) = if chosen {
        (now.accent, 4)
    } else {
        (now.muted, 1)
    };
    canvas.round(area, 32.0, ring, if chosen { 255 } else { 90 });
    let inner = Rect::new(
        area.x + width,
        area.y + width,
        area.width - 2 * width,
        area.height - 2 * width,
    );
    canvas.round(inner, 32.0 - width as f32, fill, 255);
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

pub fn draw(canvas: &mut Canvas, fonts: &Fonts, now: Theme) {
    canvas.gradient(now.top, now.bottom);
    canvas.text(&fonts.semibold, "Themes", 40, 48, 56.0, now.text);
    for (title, y) in [("Ready-made", 146), ("Colours", 598), ("Icon pack", 778)] {
        canvas.text(&fonts.semibold, title, 40, y, 26.0, now.accent);
    }
    for (index, (name, light, pack)) in (0..).zip(PRESETS) {
        let look = Theme::new(light, pack);
        let area = preset_card(index);
        panel(canvas, now, area, look.top, look == now);
        for (column, &glyph) in (0..).zip(&SAMPLES[..3]) {
            let at = (area.x + 33 + column * 96, area.y + 28);
            sample(canvas, fonts, &look, glyph, at, 72);
        }
        let middle = area.x + area.width / 2;
        let (font, y) = (&fonts.semibold, area.y + 120);
        centred(canvas, font, name, middle, y, 30.0, look.text);
    }
    for (index, (label, light)) in (0..).zip([("Dark", false), ("Light", true)]) {
        let area = mode_button(index);
        let look = Theme::new(light, now.pack);
        panel(canvas, now, area, look.top, light == now.is_light());
        let middle = area.x + area.width / 2;
        centred(
            canvas,
            &fonts.semibold,
            label,
            middle,
            area.y + 30,
            30.0,
            look.text,
        );
    }
    for (index, &pack) in (0..).zip(Pack::ALL) {
        let area = pack_row(index);
        panel(canvas, now, area, now.top, pack == now.pack);
        let look = Theme::new(now.is_light(), pack);
        canvas.text(
            &fonts.semibold,
            pack.title(),
            area.x + 32,
            area.y + 48,
            32.0,
            now.text,
        );
        for (column, &glyph) in (0..).zip(&SAMPLES) {
            let at = (area.x + 250 + column * 100, area.y + 27);
            sample(canvas, fonts, &look, glyph, at, 80);
        }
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
        assert_eq!(at(100, 680), Some(Theme::new(false, Pack::Line)));
        assert_eq!(at(100, 1180), Some(Theme::new(true, Pack::Mono)));
        assert_eq!(at(100, 100), None);
        assert!(choices(now).iter().all(|(a, _)| a.y + a.height <= HEIGHT));
    }
}
