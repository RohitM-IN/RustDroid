//! The colours of the system. Applications take them from here, so that screens match.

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
};

impl Theme {
    /// The theme for a value of the `ui.theme` setting.
    pub fn named(setting: Option<&str>) -> Self {
        match setting {
            Some("light") => LIGHT,
            _ => DARK,
        }
    }
}

/// The theme the user has chosen, as the system has it now.
#[cfg(target_os = "linux")]
pub fn current() -> Result<Theme, rd_service::Error> {
    use rd_interfaces::config::{Get, NAME, THEME};
    let chosen = rd_service::connect(NAME)?.invoke::<Get>(&THEME.into())?;
    Ok(Theme::named(chosen.as_deref()))
}
