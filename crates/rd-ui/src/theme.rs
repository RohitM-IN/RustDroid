//! The colours of the system, and which look paints with them. Applications take them from here,
//! so that screens match. Shapes and sizes are the look's: see [`crate::skin`].

use crate::icons::Pack;
use crate::skin::Look;

/// `0xRRGGBB` values; `card_alpha` is out of 255.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    pub top: u32,
    pub bottom: u32,
    /// Two patches of light in the wallpaper.
    pub warm: u32,
    pub cool: u32,
    pub glow_alpha: u8,
    pub card: u32,
    pub card_alpha: u8,
    pub text: u32,
    pub muted: u32,
    pub accent: u32,
    pub on_accent: u32,
    /// What cannot be undone, and text on it.
    pub danger: u32,
    pub on_danger: u32,
    /// How controls are shaped and painted.
    pub look: Look,
    /// How icons look.
    pub pack: Pack,
    /// How the home screen is laid out.
    pub style: HomeStyle,
}

/// The layouts of the home screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HomeStyle {
    Ribbon,
    Horizon,
    Monogram,
    Split,
    Dial,
}

impl HomeStyle {
    pub const ALL: &[Self] = &[
        Self::Ribbon,
        Self::Horizon,
        Self::Monogram,
        Self::Split,
        Self::Dial,
    ];

    /// As the setting holds it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Ribbon => "ribbon",
            Self::Horizon => "horizon",
            Self::Monogram => "monogram",
            Self::Split => "split",
            Self::Dial => "dial",
        }
    }

    /// As the user sees it.
    pub fn title(self) -> &'static str {
        match self {
            Self::Ribbon => "Ribbon",
            Self::Horizon => "Horizon",
            Self::Monogram => "Monogram",
            Self::Split => "Split",
            Self::Dial => "Dial",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|s| s.name() == name)
    }
}

pub const DARK: Theme = Theme {
    top: 0x17_1426,
    bottom: 0x0B_0B12,
    warm: 0xE8_6A3C,
    cool: 0x5B_4BD6,
    glow_alpha: 120,
    card: 0xFF_FFFF,
    card_alpha: 22,
    text: 0xF6_F3FA,
    muted: 0xA9_A3B8,
    accent: 0xFF_8A5C,
    on_accent: 0x23_0F07,
    danger: 0xE5_484D,
    on_danger: 0xFF_FFFF,
    look: Look::Standard,
    pack: Pack::Orbit,
    style: HomeStyle::Ribbon,
};

pub const LIGHT: Theme = Theme {
    top: 0xF8_F4F2,
    bottom: 0xEC_EAF4,
    warm: 0xFF_B08A,
    cool: 0xA9_9CFF,
    glow_alpha: 120,
    card: 0xFF_FFFF,
    card_alpha: 200,
    text: 0x1C_1826,
    muted: 0x6A_6478,
    accent: 0xC2_4E20,
    on_accent: 0xFF_FFFF,
    danger: 0xE5_484D,
    on_danger: 0xFF_FFFF,
    look: Look::Standard,
    pack: Pack::Orbit,
    style: HomeStyle::Ribbon,
};

impl Theme {
    pub fn new(light: bool, pack: Pack) -> Self {
        let colours = if light { LIGHT } else { DARK };
        Self { pack, ..colours }
    }

    pub fn is_light(&self) -> bool {
        self.top == LIGHT.top
    }

    /// The same theme with another home screen.
    pub fn with_style(self, style: HomeStyle) -> Self {
        Self { style, ..self }
    }

    /// The same icons and home screen in the other colours.
    pub fn with_light(self, light: bool) -> Self {
        let other = Self::new(light, self.pack).with_style(self.style);
        Self {
            look: self.look,
            ..other
        }
    }

    /// The theme for a value of the `ui.theme` setting: `dark` or `light`, then optionally the
    /// icon pack and the home style, each after a colon. Anything not understood is the default.
    pub fn named(setting: Option<&str>) -> Self {
        let mut parts = setting.unwrap_or_default().split(':');
        let light = parts.next() == Some("light");
        let pack = parts.next().and_then(Pack::named).unwrap_or(Pack::Orbit);
        let style = parts.next().and_then(HomeStyle::named);
        Self::new(light, pack).with_style(style.unwrap_or(HomeStyle::Ribbon))
    }

    /// As the setting holds it.
    pub fn value(&self) -> String {
        let mode = if self.is_light() { "light" } else { "dark" };
        format!("{mode}:{}:{}", self.pack.name(), self.style.name())
    }
}

/// The theme the user has chosen, as the system has it now.
#[cfg(target_os = "linux")]
pub fn current() -> Result<Theme, rd_service::Error> {
    use rd_interfaces::config::{Get, NAME, THEME};
    let chosen = rd_service::connect(NAME)?.invoke::<Get>(&THEME.into())?;
    Ok(Theme::named(chosen.as_deref()))
}

/// Changes the system's theme, and has every window redraw at once. For system programs.
#[cfg(target_os = "linux")]
pub fn choose(theme: Theme) -> Result<(), rd_service::Error> {
    use rd_interfaces::config::{NAME, Set, THEME};
    use rd_interfaces::window;
    rd_service::connect(NAME)?.invoke::<Set>(&(THEME.into(), theme.value()))?;
    rd_service::connect(window::NAME)?.invoke::<window::Restyle>(&())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_setting_is_read_back_as_written() {
        for light in [false, true] {
            for &pack in Pack::ALL {
                for &style in HomeStyle::ALL {
                    let theme = Theme::new(light, pack).with_style(style);
                    assert_eq!(Theme::named(Some(&theme.value())), theme);
                }
            }
        }
        assert_eq!(Theme::named(Some("light")), LIGHT);
        assert_eq!(Theme::named(Some("x:y")), DARK);
        assert_eq!(Theme::named(None), DARK);
    }
}
