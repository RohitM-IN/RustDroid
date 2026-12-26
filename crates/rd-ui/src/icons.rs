//! The system's icon pack. An application names one in its manifest, as `icon = "music"`; without
//! one, or with a name the pack does not have, it gets its initial. Every screen that shows an
//! icon draws it from here, so that they match.

use crate::theme::Theme;
use crate::{Canvas, Fonts, Ink, Rect, centred};

const WHITE: u32 = 0xFF_FFFF;

/// How a symbol and what is behind it are coloured.
#[derive(Debug, Clone, Copy)]
pub struct Style {
    pub tile: u32,
    /// Of the symbol.
    pub ink: u32,
    /// Around the tile.
    pub border: Option<u32>,
    /// A comet circling the symbol.
    pub comet: Option<u32>,
}

/// An icon pack: a look for every symbol. Each pack draws the same symbols, so that none is
/// ever missing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Pack {
    /// White symbols on colour.
    Orbit,
    /// Coloured outlines on a plain tile.
    Line,
    /// One colour, the theme's accent.
    Mono,
    /// A dark tile with a comet of the symbol's colour around it.
    Comet,
}

impl Pack {
    pub const ALL: &[Self] = &[Self::Orbit, Self::Line, Self::Mono, Self::Comet];

    /// As the setting holds it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Orbit => "orbit",
            Self::Line => "line",
            Self::Mono => "mono",
            Self::Comet => "comet",
        }
    }

    /// As the user sees it.
    pub fn title(self) -> &'static str {
        match self {
            Self::Orbit => "Orbit",
            Self::Line => "Line",
            Self::Mono => "Mono",
            Self::Comet => "Comet",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|p| p.name() == name)
    }
}

impl Theme {
    /// How an icon of this `colour` is drawn under this theme.
    pub fn icon_style(&self, colour: u32) -> Style {
        match self.pack {
            Pack::Orbit => Style {
                tile: colour,
                ink: WHITE,
                border: None,
                comet: None,
            },
            Pack::Line => Style {
                tile: if self.is_light() { WHITE } else { 0x22_1F33 },
                ink: colour,
                border: Some(colour),
                comet: None,
            },
            Pack::Mono => Style {
                tile: self.accent,
                ink: self.on_accent,
                border: None,
                comet: None,
            },
            Pack::Comet => Style {
                tile: 0x1C_1930,
                ink: WHITE,
                border: None,
                comet: Some(colour),
            },
        }
    }
}
/// For initials.
const COLOURS: [u32; 6] = [
    0xD9_5B35, 0x2F_9E6B, 0x2F_7DD1, 0xC2_417A, 0x7C_5CD6, 0x3B_8C8C,
];

macro_rules! glyphs {
    ($($glyph:ident = $name:literal on $colour:literal,)*) => {
        /// A symbol of the pack.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum Glyph {
            $($glyph,)*
        }

        impl Glyph {
            pub const ALL: &[Self] = &[$(Self::$glyph,)*];

            /// As written in a manifest.
            pub fn name(self) -> &'static str {
                match self {
                    $(Self::$glyph => $name,)*
                }
            }

            /// The colour it is drawn on.
            pub fn colour(self) -> u32 {
                match self {
                    $(Self::$glyph => $colour,)*
                }
            }
        }
    };
}

glyphs! {
    Settings = "settings" on 0x6D_5BD0,
    Info = "info" on 0xC2_417A,
    Sketch = "sketch" on 0x2F_9E6B,
    Tally = "tally" on 0xD9_5B35,
    Browser = "browser" on 0x2F_7DD1,
    Camera = "camera" on 0x8A_5A2F,
    Phone = "phone" on 0x2F_9E6B,
    Messages = "messages" on 0x5B_4BD6,
    Music = "music" on 0xC2_417A,
    Calendar = "calendar" on 0x7C_5CD6,
    Files = "files" on 0x3B_8C8C,
    Photos = "photos" on 0xD9_5B35,
    Clock = "clock" on 0x4A_5568,
    Calculator = "calculator" on 0xB8_5C2E,
    Notes = "notes" on 0x2F_6DB0,
    Maps = "maps" on 0x4F_8A3C,
    Weather = "weather" on 0x2F_8FC4,
    Tasks = "tasks" on 0x5B_6BD6,
    Terminal = "terminal" on 0x2D_3142,
    Packages = "packages" on 0xA8_5A32,
    Recorder = "recorder" on 0xB0_3A5B,
    Monitor = "monitor" on 0x3F_5E8C,
    Network = "network" on 0x2F_7DD1,
    Vault = "vault" on 0x7C_5CD6,
    Themes = "themes" on 0xB0_489B,
}

impl Glyph {
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|g| g.name() == name)
    }
}

/// What stands for one application.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AppIcon {
    /// Its initial is drawn without one.
    pub glyph: Option<Glyph>,
    pub colour: u32,
}

impl AppIcon {
    /// For the application `id`, whose manifest names `icon`, which may be empty.
    pub fn of(id: &str, icon: &str) -> Self {
        let glyph = Glyph::named(icon);
        let colour = glyph.map_or_else(
            || COLOURS[id.bytes().map(usize::from).sum::<usize>() % COLOURS.len()],
            Glyph::colour,
        );
        Self { glyph, colour }
    }
}

/// Draws on a square of 100 units a side, whose middle is (0, 0).
struct Pen<'a> {
    canvas: &'a mut Canvas,
    ink: Ink,
    middle: (f32, f32),
    scale: f32,
    /// What it draws on, for cutting holes.
    under: u32,
    /// What it draws in.
    paint: u32,
}

impl Pen<'_> {
    fn at(&self, (x, y): (f32, f32)) -> (i32, i32) {
        (
            (self.middle.0 + x * self.scale).round() as i32,
            (self.middle.1 + y * self.scale).round() as i32,
        )
    }

    fn length(&self, units: i32) -> u32 {
        (units as f32 * self.scale).round().max(1.0) as u32
    }

    /// Joins places on the screen in turn.
    fn path(&mut self, points: impl Iterator<Item = (i32, i32)>) {
        let width = self.length(4).max(2);
        self.ink.clear();
        let mut from = None;
        for to in points {
            if let Some(from) = from.replace(to) {
                self.canvas.line(&mut self.ink, from, to, width, self.paint);
            }
        }
    }

    fn line(&mut self, points: &[(i32, i32)]) {
        let places: Vec<_> = points
            .iter()
            .map(|&(x, y)| self.at((x as f32, y as f32)))
            .collect();
        self.path(places.into_iter());
    }

    /// Part of a circle, in degrees clockwise from the right.
    fn arc(&mut self, (x, y): (i32, i32), radius: i32, from: i32, to: i32) {
        let places: Vec<_> = (0..=48)
            .map(|step| {
                let turn = (from as f32 + (to - from) as f32 * step as f32 / 48.0).to_radians();
                let (sin, cos) = turn.sin_cos();
                let radius = radius as f32;
                self.at((x as f32 + cos * radius, y as f32 + sin * radius))
            })
            .collect();
        self.path(places.into_iter());
    }

    /// A whole circle, as wide as a line. Draw it before what goes inside, which it clears.
    fn ring(&mut self, centre: (i32, i32), radius: i32) {
        self.dot(centre, radius + 4, self.paint);
        self.dot(centre, radius - 4, self.under);
    }

    fn filled(&mut self, x: i32, y: i32, width: i32, height: i32, round: i32, colour: u32) {
        let (left, top) = self.at((x as f32, y as f32));
        let rect = Rect::new(
            left.max(0) as u32,
            top.max(0) as u32,
            self.length(width),
            self.length(height),
        );
        self.canvas
            .round(rect, round as f32 * self.scale, colour, 255);
    }

    fn block(&mut self, x: i32, y: i32, width: i32, height: i32, round: i32) {
        self.filled(x, y, width, height, round, self.paint);
    }

    fn dot(&mut self, centre: (i32, i32), radius: i32, colour: u32) {
        let (x, y) = self.at((centre.0 as f32, centre.1 as f32));
        let radius = self.length(radius);
        self.canvas
            .circle(x.max(0) as u32, y.max(0) as u32, radius, colour);
    }

    fn draw(&mut self, glyph: Glyph) {
        let hole = self.under;
        match glyph {
            Glyph::Settings => {
                for (y, knob) in [(-22, 12), (0, -16), (22, 4)] {
                    self.line(&[(-28, y), (28, y)]);
                    self.dot((knob, y), 9, self.paint);
                }
            }
            Glyph::Info => {
                self.ring((0, 0), 28);
                self.dot((0, -13), 5, self.paint);
                self.line(&[(0, -1), (0, 15)]);
            }
            Glyph::Sketch => {
                self.line(&[
                    (-24, 24),
                    (-20, 10),
                    (12, -22),
                    (22, -12),
                    (-10, 20),
                    (-24, 24),
                ]);
                self.line(&[(4, -14), (14, -4)]);
            }
            Glyph::Tally => {
                for x in [-21, -7, 7, 21] {
                    self.line(&[(x, -22), (x, 22)]);
                }
                self.line(&[(-30, 12), (30, -12)]);
            }
            Glyph::Browser => {
                self.ring((0, 0), 28);
                self.line(&[(-28, 0), (28, 0)]);
                self.line(&[(0, -28), (-11, -14), (-14, 0), (-11, 14), (0, 28)]);
                self.line(&[(0, -28), (11, -14), (14, 0), (11, 14), (0, 28)]);
            }
            Glyph::Camera => {
                self.block(-30, -16, 60, 42, 10);
                self.block(-12, -26, 24, 16, 5);
                self.dot((0, 5), 14, hole);
                self.dot((0, 5), 7, self.paint);
            }
            Glyph::Phone => {
                self.arc((18, -18), 40, 90, 180);
                self.line(&[(-22, -18), (-22, -26), (-10, -26), (-8, -12)]);
                self.line(&[(18, 22), (26, 22), (26, 10), (12, 8)]);
            }
            Glyph::Messages => {
                self.block(-30, -26, 60, 44, 16);
                self.line(&[(-16, 16), (-20, 28), (-4, 17)]);
                for x in [-14, 0, 14] {
                    self.dot((x, -4), 4, hole);
                }
            }
            Glyph::Music => {
                self.line(&[(-10, 18), (-10, -18), (22, -26), (22, 10)]);
                self.dot((-17, 19), 10, self.paint);
                self.dot((15, 11), 10, self.paint);
            }
            Glyph::Calendar => {
                self.block(-28, -22, 56, 50, 9);
                self.filled(-22, -8, 44, 30, 3, hole);
                self.line(&[(-13, -28), (-13, -18)]);
                self.line(&[(13, -28), (13, -18)]);
                for (x, y) in [(-11, 2), (0, 2), (11, 2), (-11, 13), (0, 13)] {
                    self.dot((x, y), 4, self.paint);
                }
            }
            Glyph::Files => {
                self.block(-30, -24, 28, 18, 6);
                self.block(-30, -15, 60, 40, 8);
            }
            Glyph::Photos => {
                self.ring((0, 0), 28);
                self.dot((9, -10), 6, self.paint);
                self.line(&[(-23, 14), (-8, -4), (3, 10), (11, 2), (23, 15)]);
            }
            Glyph::Clock => {
                self.ring((0, 0), 28);
                self.line(&[(0, -16), (0, 0), (13, 8)]);
            }
            Glyph::Calculator => {
                self.line(&[(-22, -14), (-6, -14)]);
                self.line(&[(-14, -22), (-14, -6)]);
                self.line(&[(8, -14), (24, -14)]);
                self.line(&[(-20, 10), (-8, 22)]);
                self.line(&[(-8, 10), (-20, 22)]);
                self.line(&[(8, 11), (24, 11)]);
                self.line(&[(8, 21), (24, 21)]);
            }
            Glyph::Notes => {
                self.block(-22, -28, 44, 56, 8);
                for (y, end) in [(-12, 12), (0, 12), (12, 4)] {
                    self.filled(-12, y - 2, end + 12, 5, 2, hole);
                }
            }
            Glyph::Maps => {
                self.arc((0, -8), 19, 140, 400);
                self.line(&[(-15, 4), (0, 28), (15, 4)]);
                self.dot((0, -8), 7, self.paint);
            }
            Glyph::Weather => {
                self.dot((0, 0), 13, self.paint);
                for (x, y) in [(0, 1), (1, 0), (0, -1), (-1, 0)] {
                    self.line(&[(x * 21, y * 21), (x * 28, y * 28)]);
                }
                for (x, y) in [(1, 1), (1, -1), (-1, 1), (-1, -1)] {
                    self.line(&[(x * 15, y * 15), (x * 20, y * 20)]);
                }
            }
            Glyph::Tasks => {
                self.ring((0, 0), 28);
                self.line(&[(-12, 1), (-3, 10), (14, -9)]);
            }
            Glyph::Terminal => {
                self.line(&[(-24, -16), (-8, 0), (-24, 16)]);
                self.line(&[(2, 18), (24, 18)]);
            }
            Glyph::Packages => {
                self.line(&[
                    (0, -28),
                    (26, -14),
                    (26, 14),
                    (0, 28),
                    (-26, 14),
                    (-26, -14),
                    (0, -28),
                ]);
                self.line(&[(-26, -14), (0, 0), (26, -14)]);
                self.line(&[(0, 0), (0, 28)]);
            }
            Glyph::Recorder => {
                for (x, half) in [(-24, 6), (-12, 18), (0, 28), (12, 14), (24, 8)] {
                    self.line(&[(x, -half), (x, half)]);
                }
            }
            Glyph::Monitor => {
                self.line(&[(-30, 4), (-16, 4), (-7, -20), (6, 22), (15, -4), (30, -4)]);
            }
            Glyph::Network => {
                self.dot((0, 18), 6, self.paint);
                self.arc((0, 20), 18, 225, 315);
                self.arc((0, 20), 33, 225, 315);
            }
            Glyph::Themes => {
                self.ring((0, 0), 28);
                for at in [(-11, -9), (8, -13), (14, 6)] {
                    self.dot(at, 6, self.paint);
                }
                self.dot((-6, 13), 9, self.paint);
            }
            Glyph::Vault => {
                self.line(&[
                    (0, -29),
                    (24, -19),
                    (20, 12),
                    (0, 29),
                    (-20, 12),
                    (-24, -19),
                    (0, -29),
                ]);
                self.line(&[(-10, 0), (-2, 8), (12, -8)]);
            }
        }
    }
}

impl Canvas {
    /// The symbol alone, filling a square of side `side` around `x`, `y`, drawn in `ink` on
    /// `under`.
    pub fn glyph(&mut self, glyph: Glyph, (x, y): (u32, u32), side: u32, ink: u32, under: u32) {
        let (width, height) = self.size();
        let mut pen = Pen {
            ink: Ink::new(width, height),
            canvas: self,
            middle: (x as f32, y as f32),
            scale: side as f32 / 100.0,
            under,
            paint: ink,
        };
        pen.draw(glyph);
    }

    /// An application's icon: its symbol, or the initial of `name`, on a rounded square.
    pub fn app_icon(
        &mut self,
        fonts: &Fonts,
        theme: &Theme,
        icon: AppIcon,
        name: &str,
        area: Rect,
    ) {
        let style = theme.icon_style(icon.colour);
        let radius = area.width as f32 * 0.32;
        if let Some(border) = style.border {
            self.round(area, radius, border, 255);
            let inner = Rect::new(area.x + 3, area.y + 3, area.width - 6, area.height - 6);
            self.round(inner, radius - 3.0, style.tile, 255);
        } else {
            self.round(area, radius, style.tile, 255);
        }
        let (x, y) = (area.x + area.width / 2, area.y + area.height / 2);
        let mut side = area.width;
        if let Some(colour) = style.comet {
            let radius = area.width as f32 * 0.4;
            let width = (area.width as f32 / 50.0).max(1.5);
            self.comet((x, y), radius, width, 0.875, 0.7, colour);
            let reach = (radius * std::f32::consts::FRAC_1_SQRT_2) as u32;
            let dot = (area.width / 22).max(3);
            self.circle(x + reach, y.saturating_sub(reach), dot, colour);
            // Room for the comet.
            side = side * 3 / 4;
        }
        if let Some(glyph) = icon.glyph {
            self.glyph(glyph, (x, y), side, style.ink, style.tile);
        } else {
            let initial: String = name.chars().take(1).flat_map(char::to_uppercase).collect();
            let size = side as f32 / 2.0;
            let top = y.saturating_sub((size * 0.6) as u32);
            centred(self, &fonts.semibold, &initial, x, top, size, style.ink);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glyphs_are_found_by_name_and_each_draws_inside_its_square() {
        for &glyph in Glyph::ALL {
            assert_eq!(Glyph::named(glyph.name()), Some(glyph));
            let mut canvas = Canvas::new(100, 100);
            canvas.glyph(glyph, (50, 50), 100, 0x00FF_FFFF, 0);
            assert!(canvas.pixels().contains(&255), "{}", glyph.name());
            assert_eq!(canvas.colour_at(2, 2), 0, "{}", glyph.name());
        }
        assert_eq!(AppIcon::of("a.b", "nothing").glyph, None);
    }

    /// Writes the whole pack as raw pixels, to be looked at.
    #[test]
    #[ignore = "run by hand with RD_SHEET set to a file"]
    fn sheet() {
        let mut canvas = Canvas::new(960, 800);
        canvas.fill(Rect::new(0, 0, 960, 800), 0x17_1426);
        for (at, &glyph) in (0u32..).zip(Glyph::ALL) {
            let area = Rect::new(at % 6 * 160 + 20, at / 6 * 160 + 20, 120, 120);
            canvas.round(area, 38.0, glyph.colour(), 255);
            let middle = (area.x + 60, area.y + 60);
            canvas.glyph(glyph, middle, 120, 0x00FF_FFFF, glyph.colour());
        }
        std::fs::write(std::env::var("RD_SHEET").unwrap(), canvas.pixels()).unwrap();
    }
}
