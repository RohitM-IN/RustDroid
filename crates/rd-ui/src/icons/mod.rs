//! The system's icon pack. An application names one in its manifest, as `icon = "music"`; without
//! one, or with a name the pack does not have, it gets its initial. Every screen that shows an
//! icon draws it from here, so that they match.

mod app;
mod pack;
mod pen;
#[cfg(test)]
mod tests;

pub use app::{AppIcon, Own};
pub use pack::{APP_ICON, Pack, REQUIRED, check_app_icon, is_icon_name, replace};
pub(crate) use pack::{Drawn, Section};

use self::pack::Colour;
use self::pen::Pen;
use crate::Canvas;
use crate::Fonts;
use crate::Ink;
use crate::Rect;
use crate::centred;
use crate::theme::{Theme, contrast_ratio};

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
    /// Roundness of the tile's corners, as a part of its width.
    pub corner: f32,
}

/// Text and symbols must stand out this far from what they are on.
const FAINT: f32 = 3.0;

/// `ink` made to stand out from `tile`: itself if it does, or else lighter or darker by as
/// little as it takes. No pack can draw a symbol that cannot be seen.
fn legible(ink: u32, tile: u32) -> u32 {
    let towards = if contrast_ratio(WHITE, tile) >= contrast_ratio(0, tile) {
        WHITE
    } else {
        0
    };
    (0..=8)
        .map(|step| mix(ink, towards, step as f32 / 8.0))
        .find(|&found| contrast_ratio(found, tile) >= FAINT)
        .unwrap_or(towards)
}

fn mix(from: u32, to: u32, far: f32) -> u32 {
    let part = |shift: u32| {
        let (a, b) = (
            ((from >> shift) & 0xFF) as f32,
            ((to >> shift) & 0xFF) as f32,
        );
        ((a + (b - a) * far).round() as u32) << shift
    };
    part(16) | part(8) | part(0)
}

impl Theme {
    /// How an icon of this `colour` is drawn under this theme.
    pub fn icon_style(&self, colour: u32) -> Style {
        let rules = self.pack.rules();
        let resolve = |from: Colour| match from {
            Colour::App => colour,
            Colour::Accent => self.accent,
            Colour::OnAccent => self.on_accent,
            Colour::Paper if self.is_light() => WHITE,
            Colour::Paper => 0x22_1F33,
            Colour::Fixed(fixed) => fixed,
        };
        let tile = resolve(rules.tile);
        Style {
            tile,
            ink: legible(resolve(rules.ink), tile),
            border: rules.border.map(resolve),
            comet: rules.comet.map(resolve),
            corner: f32::from(rules.corner) / 100.0,
        }
    }
}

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

impl Canvas {
    /// The symbol alone, as `pack` draws it, filling a square of side `side` around `x`, `y`, drawn in `ink` on
    /// `under`.
    pub fn glyph(
        &mut self,
        (pack, glyph): (Pack, Glyph),
        (x, y): (u32, u32),
        side: u32,
        ink: u32,
        under: u32,
    ) {
        self.symbol(pack.shapes(glyph), (x, y), side, ink, under);
    }

    fn symbol(
        &mut self,
        shapes: &[pack::Shape],
        (x, y): (u32, u32),
        side: u32,
        ink: u32,
        under: u32,
    ) {
        let (width, height) = self.size();
        let mut pen = Pen {
            ink: Ink::new(width, height),
            canvas: self,
            middle: (x as f32, y as f32),
            scale: side as f32 / 100.0,
            under,
            paint: ink,
        };
        pen.draw(shapes);
    }

    /// An application's icon on a rounded square: the pack's drawing of what it asks for, else
    /// its own, else the system's symbol, else the initial of `name`.
    pub fn app_icon(
        &mut self,
        fonts: &Fonts,
        theme: &Theme,
        icon: AppIcon,
        name: &str,
        area: Rect,
    ) {
        let (style, (x, y), side) = self.tile(theme, icon.colour, area);
        if let Some(shapes) = icon.shapes(theme.pack) {
            self.symbol(shapes, (x, y), side, style.ink, style.tile);
        } else {
            let initial: String = name.chars().take(1).flat_map(char::to_uppercase).collect();
            let size = side as f32 / 2.0;
            let top = y.saturating_sub((size * 0.6) as u32);
            centred(self, &fonts.semibold, &initial, x, top, size, style.ink);
        }
    }

    /// An icon's tile, and where its symbol goes and how large.
    fn tile(&mut self, theme: &Theme, colour: u32, area: Rect) -> (Style, (u32, u32), u32) {
        let style = theme.icon_style(colour);
        let radius = area.width as f32 * style.corner;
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
        (style, (x, y), side)
    }

    /// As [`Canvas::app_icon`] draws it, for an icon that has a symbol or a drawing of its own;
    /// one with neither is left a bare tile.
    pub fn symbol_icon(&mut self, theme: &Theme, icon: AppIcon, area: Rect) {
        let (style, middle, side) = self.tile(theme, icon.colour, area);
        if let Some(shapes) = icon.shapes(theme.pack) {
            self.symbol(shapes, middle, side, style.ink, style.tile);
        }
    }
}
