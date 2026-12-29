//! The system's icon pack. An application names one in its manifest, as `icon = "music"`; without
//! one, or with a name the pack does not have, it gets its initial. Every screen that shows an
//! icon draws it from here, so that they match.

mod app;
mod pen;
#[cfg(test)]
mod tests;

pub use app::AppIcon;

use self::pen::Pen;
use crate::Canvas;
use crate::Fonts;
use crate::Ink;
use crate::Rect;
use crate::centred;
use crate::theme::Theme;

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
