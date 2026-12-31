//! The pictures the store is made of. A theme is shown by drawing the real home screen in it,
//! so what is seen is what is got.

use rd_launcher::motion::Motion;
use rd_launcher::ribbon::{Art, Home};
use rd_launcher::{data, layout};
use rd_sdk::design::Paint;
use rd_sdk::{Canvas, Fonts, Rect, sized, sizedf};
use rd_ui::Typeface;
use rd_ui::icons::{AppIcon, Glyph};
use rd_ui::screen_size;
use rd_ui::theme::Theme;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

/// Pictures kept at most; all are dropped beyond it.
const KEPT: usize = 40;

/// A home screen by its theme's value and its size.
type Drawn = HashMap<(String, u32, u32), Rc<Canvas>>;

/// Home screens already drawn, by theme and size.
#[derive(Clone, Default)]
pub struct Pictures {
    home: Rc<RefCell<Option<Home>>>,
    /// Goes up whenever what the pictures are drawn from changes.
    turn: Rc<Cell<u32>>,
    drawn: Rc<RefCell<Drawn>>,
    /// Each typeface once loaded.
    faces: Rc<RefCell<HashMap<Typeface, Rc<Fonts>>>>,
}

impl Pictures {
    /// Reads what the home screen shows, dropping what was drawn from the old.
    pub fn read(&self) {
        let Ok(home) = data::read() else {
            return;
        };
        let changed = self
            .home
            .borrow()
            .as_ref()
            .is_none_or(|old| old.apps != home.apps);
        if changed {
            self.drawn.borrow_mut().clear();
            *self.home.borrow_mut() = Some(home);
            self.turn.set(self.turn.get() + 1);
        }
    }

    pub fn turn(&self) -> u32 {
        self.turn.get()
    }

    /// Whether the applications are yet to be heard of, as while the application manager is
    /// busy bringing this one up.
    pub fn bare(&self) -> bool {
        self.home
            .borrow()
            .as_ref()
            .is_none_or(|home| home.apps.is_empty())
    }

    /// The fonts of one typeface.
    pub fn face(&self, face: Typeface) -> Option<Rc<Fonts>> {
        if let Some(found) = self.faces.borrow().get(&face) {
            return Some(found.clone());
        }
        let loaded = Rc::new(Fonts::of(face).ok()?);
        self.faces.borrow_mut().insert(face, loaded.clone());
        Some(loaded)
    }

    /// The home screen in `look`, `width` by `height` pixels.
    pub fn home(&self, fonts: &Fonts, look: Theme, width: u32, height: u32) -> Rc<Canvas> {
        let key = (look.value(), width, height);
        if let Some(found) = self.drawn.borrow().get(&key) {
            return found.clone();
        }
        let (wide, high) = screen_size();
        let mut canvas = Canvas::new(wide, high);
        match self.home.borrow().clone() {
            Some(mut home) => {
                home.theme = look;
                let mut motion = Motion::new();
                motion.pages = layout::pages(home.apps.len());
                // In the look's own typeface, which need not be the one in force.
                let own = self.face(look.font);
                let fonts = own.as_deref().unwrap_or(fonts);
                Art::new(fonts, home).compose(&mut canvas, &motion, 1.0, None);
                // The Home bar, which belongs to another program.
                let pill = Rect::new(rd_sdk::across(250), high - sized(42), sized(220), sized(12));
                canvas.round(pill, sizedf(6.0), look.text, 255);
            }
            None => canvas.gradient(look.top, look.bottom),
        }
        let small = Rc::new(canvas.shrunk(width, height));
        let mut drawn = self.drawn.borrow_mut();
        if drawn.len() >= KEPT {
            drawn.clear();
        }
        drawn.insert(key, small.clone());
        small
    }
}

/// The wallpaper of `look` alone.
pub fn wallpaper(look: &Theme, width: u32, height: u32) -> Canvas {
    let mut canvas = Canvas::new(width, height);
    canvas.gradient(look.top, look.bottom);
    // Where the home screen puts its lights, on a screen 720 by 1440.
    let lights = [(660, 160, 520, look.cool), (20, 900, 480, look.warm)];
    for (x, y, radius, colour) in lights {
        let centre = ((width * x / 720) as i32, (height * y / 1440) as i32);
        canvas.glow(centre, width * radius / 720, colour, look.glow_alpha);
    }
    canvas
}

/// Words in the middle of `area`, from `top` down.
pub fn centred(paint: &mut Paint<'_>, area: Rect, top: u32, text: &str, size: f32, rgb: u32) {
    let font = &paint.fonts.semibold;
    let size = paint.units.text(size);
    let x = area.x + area.width.saturating_sub(font.width(text, size)) / 2;
    paint.canvas.text(font, text, x, top, size, rgb);
}

/// Nine icons of a look on a panel of its background.
pub fn icons(paint: &mut Paint<'_>, look: &Theme, area: Rect) {
    let radius = paint.units.px(20) as f32;
    paint.canvas.shaded(area, radius, look.top, look.bottom);
    let side = area.width / 4;
    let gap = (area.width - 3 * side) / 4;
    let top = area.y + (area.height.saturating_sub(3 * side + 2 * gap)) / 2;
    let glyphs = [
        Glyph::Phone,
        Glyph::Messages,
        Glyph::Camera,
        Glyph::Music,
        Glyph::Photos,
        Glyph::Clock,
        Glyph::Calendar,
        Glyph::Files,
        Glyph::Settings,
    ];
    for (at, glyph) in (0..).zip(glyphs) {
        let icon = AppIcon::of("", glyph.name());
        let square = Rect::new(
            area.x + gap + (at % 3) * (side + gap),
            top + (at / 3) * (side + gap),
            side,
            side,
        );
        paint.canvas.app_icon(paint.fonts, look, icon, "", square);
    }
}

/// A wide poster: two large words, a line under them, and three screens fanned out in the
/// colours of `looks`.
pub fn banner(paint: &mut Paint<'_>, words: [&str; 2], line: &str, looks: [Theme; 3]) {
    let units = paint.units;
    let area = paint.area;
    let lead = looks[0];
    let radius = units.px(24) as f32;
    let mut poster = Canvas::new(area.width, area.height);
    poster.gradient(lead.warm, lead.cool);
    let shade = units.px(190);
    poster.glow((0, area.height as i32), shade, 0x00_0000, 170);
    for (at, look) in (0..).zip(looks) {
        let (wide, high) = (units.px(56), units.px(112));
        let screen = Rect::new(
            area.width.saturating_sub(units.px(164) - at * units.px(46)),
            units.px(12) + at.abs_diff(1) * units.px(12),
            wide,
            high.min(area.height.saturating_sub(units.px(20))),
        );
        poster.shadow(screen, units.px(10) as f32, units.px(8), 110);
        let small = wallpaper(&look, screen.width, screen.height);
        poster.rounded(&small, screen, units.px(10) as f32);
        let dot = (screen.x + screen.width / 2, screen.y + screen.height / 3);
        poster.ring(
            dot,
            units.px(14) as f32,
            units.px(2) as f32,
            look.accent,
            255,
        );
    }
    paint.canvas.rounded(&poster, area, radius);
    let font = &paint.fonts.semibold;
    let left = area.x + units.px(18);
    let mut top = area.y + units.px(24);
    for word in words {
        paint
            .canvas
            .text(font, word, left, top, units.text(52.0), 0xFF_FFFF);
        top += units.px(30);
    }
    let small = &paint.fonts.regular;
    paint.canvas.text(
        small,
        line,
        left,
        top + units.px(10),
        units.text(24.0),
        0xFF_FFFF,
    );
}

/// A card that shows a typeface: large letters and a line in it.
pub fn specimen(paint: &mut Paint<'_>, fonts: &Fonts, look: &Theme, area: Rect) {
    let units = paint.units;
    let radius = units.px(20) as f32;
    paint.canvas.shaded(area, radius, look.cool, look.warm);
    // Dimmed, so that the letters read on any theme's lights.
    paint.canvas.round(area, radius, 0x00_0000, 110);
    let lines = [
        ("Aa", 92.0, area.height / 6, true),
        ("The quick brown fox", 22.0, area.height * 5 / 8, false),
        (
            "0123456789",
            22.0,
            area.height * 5 / 8 + units.px(22),
            false,
        ),
    ];
    for (text, size, down, strong) in lines {
        let font = if strong {
            &fonts.semibold
        } else {
            &fonts.regular
        };
        let size = units.text(size);
        let x = area.x + area.width.saturating_sub(font.width(text, size)) / 2;
        paint
            .canvas
            .text(font, text, x, area.y + down, size, 0xFF_FFFF);
    }
}
