//! The colours of the system, and which look paints with them. Applications take them from here,
//! so that screens match. Shapes and sizes are the look's: see [`crate::skin`].

use crate::font::{self, Typeface};
use crate::icons::Pack;
use crate::skin::Look;
use std::sync::atomic::{AtomicBool, Ordering};

/// `0xRRGGBB` values; `card_alpha` is out of 255.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    /// Dark text on a light background, rather than the other way about.
    light: bool,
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
    /// What everything is written in.
    pub font: Typeface,
    /// How the home screen is laid out.
    pub style: HomeStyle,
    /// Text and cards stand out as far as they can.
    pub contrast: bool,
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

/// The colours a theme may choose for itself. Text, cards and warnings stay the system's, so
/// that every theme reads alike.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub accent: u32,
    /// The wallpaper, from its top to its bottom.
    pub top: u32,
    pub bottom: u32,
    /// The two patches of light in it.
    pub warm: u32,
    pub cool: u32,
}

/// Why a palette is refused: something would be too faint to make out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unreadable {
    Text,
    QuietText,
    Accent,
}

impl std::fmt::Display for Unreadable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Text => "text would be hard to read on these colours",
            Self::QuietText => "quiet text would be hard to read on these colours",
            Self::Accent => "the accent would not stand out from the background",
        })
    }
}

/// Text on an accent too light for white.
const INK: u32 = 0x11_1111;

/// How light a colour looks, from 0 to 1.
fn luminance(rgb: u32) -> f32 {
    let linear = |shift: u32| {
        let part = ((rgb >> shift) & 0xFF) as f32 / 255.0;
        if part <= 0.04045 {
            part / 12.92
        } else {
            ((part + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(16) + 0.7152 * linear(8) + 0.0722 * linear(0)
}

/// How far apart two colours are to the eye, from 1 to 21.
pub fn contrast_ratio(one: u32, other: u32) -> f32 {
    let (one, other) = (luminance(one), luminance(other));
    (one.max(other) + 0.05) / (one.min(other) + 0.05)
}

/// `colour` laid over `below`, `alpha` out of 255.
fn over(colour: u32, below: u32, alpha: u8) -> u32 {
    let part = |shift: u32| {
        let (top, low) = ((colour >> shift) & 0xFF, (below >> shift) & 0xFF);
        ((top * u32::from(alpha) + low * (255 - u32::from(alpha))) / 255) << shift
    };
    part(16) | part(8) | part(0)
}

pub const DARK: Theme = Theme {
    light: false,
    top: 0x00_0000,
    bottom: 0x00_0000,
    warm: 0x6A_2A28,
    cool: 0x23_2B45,
    glow_alpha: 120,
    card: 0xFF_FFFF,
    card_alpha: 33,
    text: 0xF2_F2F2,
    muted: 0x9C_9C9C,
    accent: 0xE8_605A,
    on_accent: 0xFF_FFFF,
    danger: 0xE5_484D,
    on_danger: 0xFF_FFFF,
    look: Look::Standard,
    pack: Pack::ORBIT,
    font: Typeface::Inter,
    style: HomeStyle::Ribbon,
    contrast: false,
};

pub const LIGHT: Theme = Theme {
    light: true,
    top: 0xF4_F4F4,
    bottom: 0xEE_EEEE,
    warm: 0xFF_B08A,
    cool: 0xC4_CCE8,
    glow_alpha: 120,
    card: 0xFF_FFFF,
    card_alpha: 255,
    text: 0x1C_1826,
    muted: 0x6B_6B6B,
    accent: 0xD1_3F39,
    on_accent: 0xFF_FFFF,
    danger: 0xE5_484D,
    on_danger: 0xFF_FFFF,
    look: Look::Standard,
    pack: Pack::ORBIT,
    font: Typeface::Inter,
    style: HomeStyle::Ribbon,
    contrast: false,
};

impl Theme {
    pub fn new(light: bool, pack: Pack) -> Self {
        let colours = if light { LIGHT } else { DARK };
        Self { pack, ..colours }
    }

    pub fn is_light(&self) -> bool {
        self.light
    }

    pub fn palette(&self) -> Palette {
        Palette {
            accent: self.accent,
            top: self.top,
            bottom: self.bottom,
            warm: self.warm,
            cool: self.cool,
        }
    }

    /// The same theme in other colours, if everything can still be read on them.
    pub fn with_palette(self, palette: Palette) -> Result<Self, Unreadable> {
        let system = if self.light { LIGHT } else { DARK };
        let plain = [palette.top, palette.bottom];
        for ground in plain {
            // Where the light falls, and a card over that or over the plain background.
            let lit = [palette.warm, palette.cool].map(|g| over(g, ground, system.glow_alpha));
            let cards = [ground, lit[0], lit[1]].map(|b| over(system.card, b, system.card_alpha));
            for (behind, quiet) in [(ground, 4.4)]
                .into_iter()
                .chain(lit.into_iter().chain(cards).map(|b| (b, 3.0)))
            {
                if contrast_ratio(system.text, behind) < 4.5 {
                    return Err(Unreadable::Text);
                }
                if contrast_ratio(system.muted, behind) < quiet {
                    return Err(Unreadable::QuietText);
                }
                if contrast_ratio(palette.accent, behind) < 3.0 {
                    return Err(Unreadable::Accent);
                }
            }
        }
        let on_accent = if contrast_ratio(system.on_accent, palette.accent) >= 3.0 {
            system.on_accent
        } else {
            INK
        };
        Ok(Self {
            accent: palette.accent,
            top: palette.top,
            bottom: palette.bottom,
            warm: palette.warm,
            cool: palette.cool,
            on_accent,
            ..self
        })
    }

    /// The same theme with another home screen.
    pub fn with_style(self, style: HomeStyle) -> Self {
        Self { style, ..self }
    }

    /// The same theme with other icons.
    pub fn with_pack(self, pack: Pack) -> Self {
        Self { pack, ..self }
    }

    /// The same theme in another typeface.
    pub fn with_font(self, font: Typeface) -> Self {
        Self { font, ..self }
    }

    /// The same theme with text as large as `large` says.
    pub fn with_large_text(self, large: bool) -> Self {
        let look = if large { Look::Large } else { Look::Standard };
        Self { look, ..self }
    }

    pub fn large_text(&self) -> bool {
        self.look == Look::Large
    }

    /// The same theme with more or less contrast.
    pub fn with_contrast(self, contrast: bool) -> Self {
        let plain = if self.is_light() { LIGHT } else { DARK };
        let (text, muted, card_alpha) = match (contrast, self.is_light()) {
            (false, _) => (plain.text, plain.muted, plain.card_alpha),
            (true, false) => (0xFF_FFFF, 0xE4_E4E4, 56),
            (true, true) => (0x00_0000, 0x26_2230, 255),
        };
        Self {
            text,
            muted,
            card_alpha,
            contrast,
            ..self
        }
    }

    /// The same icons and home screen in the system's own light or dark colours.
    pub fn with_light(self, light: bool) -> Self {
        let other = Self::new(light, self.pack)
            .with_style(self.style)
            .with_contrast(self.contrast);
        Self {
            look: self.look,
            font: self.font,
            ..other
        }
    }

    /// The theme for a value of the `ui.theme` setting: `dark` or `light`, then optionally the
    /// icon pack and the home style, each after a colon. A typeface follows as `font=`. Colours of its own follow as `paint=`
    /// and five colours: accent, top, bottom and the two lights. Anything not understood, and
    /// colours nothing could be read on, give the default.
    pub fn named(setting: Option<&str>) -> Self {
        let mut parts = setting.unwrap_or_default().split(':');
        let light = parts.next() == Some("light");
        let pack = parts.next().and_then(Pack::named).unwrap_or(Pack::ORBIT);
        let style = parts.next().and_then(HomeStyle::named);
        // What helps the eyes follows, each by its name.
        let asked: Vec<&str> = parts.collect();
        let plain = Self::new(light, pack);
        let painted = asked
            .iter()
            .find_map(|part| part.strip_prefix("paint="))
            .and_then(palette)
            .and_then(|palette| plain.with_palette(palette).ok());
        let face = asked
            .iter()
            .find_map(|part| part.strip_prefix("font="))
            .and_then(Typeface::named);
        painted
            .unwrap_or(plain)
            .with_font(face.unwrap_or_default())
            .with_style(style.unwrap_or(HomeStyle::Ribbon))
            .with_large_text(asked.contains(&"large"))
            .with_contrast(asked.contains(&"contrast"))
    }

    /// As the setting holds it.
    pub fn value(&self) -> String {
        let mode = if self.is_light() { "light" } else { "dark" };
        let large = if self.large_text() { ":large" } else { "" };
        let contrast = if self.contrast { ":contrast" } else { "" };
        let (pack, style) = (self.pack.name(), self.style.name());
        let own = self.palette();
        let paint = if own == Self::new(self.light, self.pack).palette() {
            String::new()
        } else {
            let Palette {
                accent,
                top,
                bottom,
                warm,
                cool,
            } = own;
            format!(":paint={accent:06x}.{top:06x}.{bottom:06x}.{warm:06x}.{cool:06x}")
        };
        let face = if self.font == Typeface::default() {
            String::new()
        } else {
            format!(":font={}", self.font.name())
        };
        format!("{mode}:{pack}:{style}{paint}{face}{large}{contrast}")
    }
}

/// A file as one line, which is all a setting can hold.
pub fn packed(text: &str) -> String {
    text.trim()
        .replace('\\', "\\\\")
        .replace('\r', "")
        .replace('\t', " ")
        .replace('\n', "\\n")
}

/// What [`packed`] was given.
pub fn unpacked(line: &str) -> String {
    let mut text = String::with_capacity(line.len());
    let mut letters = line.chars();
    while let Some(letter) = letters.next() {
        match letter {
            '\\' => match letters.next() {
                Some('n') => text.push('\n'),
                Some(other) => text.push(other),
                None => {}
            },
            other => text.push(other),
        }
    }
    text
}

/// A colour written as six hexadecimal digits.
pub fn colour(text: &str) -> Option<u32> {
    let digits = text.len() == 6 && text.bytes().all(|b| b.is_ascii_hexdigit());
    digits.then(|| u32::from_str_radix(text, 16).ok()).flatten()
}

fn palette(written: &str) -> Option<Palette> {
    let mut colours = written.split('.').map(colour);
    let mut next = || colours.next().flatten();
    let found = Palette {
        accent: next()?,
        top: next()?,
        bottom: next()?,
        warm: next()?,
        cool: next()?,
    };
    colours.next().is_none().then_some(found)
}

/// Whether the theme last read asks for larger text.
static LARGE: AtomicBool = AtomicBool::new(false);

/// The look of the theme last read, for laying out what is not being drawn just now.
pub fn look() -> Look {
    if LARGE.load(Ordering::Relaxed) {
        Look::Large
    } else {
        Look::Standard
    }
}

/// The theme the user has chosen, as the system has it now.
#[cfg(target_os = "linux")]
pub fn current() -> Result<Theme, rd_service::Error> {
    use rd_interfaces::config::{Get, ICONS, NAME, THEME};
    let mut config = rd_service::connect(NAME)?;
    let chosen = config.invoke::<Get>(&THEME.into())?;
    // A pack that is not the system's comes with the setting, for every program to draw.
    let pack = chosen.as_deref().and_then(|value| value.split(':').nth(1));
    if let Some(id) = pack
        && !Pack::BUILT.iter().any(|built| built.name() == id)
        && let Some(carried) = config.invoke::<Get>(&ICONS.into())?
        && let Err(why) = Pack::add(id, &unpacked(&carried))
    {
        println!("[THEME] cannot use the icons `{id}`: {why}");
    }
    let theme = Theme::named(chosen.as_deref());
    LARGE.store(theme.large_text(), Ordering::Relaxed);
    font::follow(theme.font);
    Ok(theme)
}

/// Changes the system's theme, and has every window redraw at once. For system programs.
#[cfg(target_os = "linux")]
pub fn choose(theme: Theme) -> Result<(), rd_service::Error> {
    use rd_interfaces::config::{ICONS, NAME, Set, THEME};
    use rd_interfaces::window;
    let mut config = rd_service::connect(NAME)?;
    // Before the setting that names it, so that no program looks for one that is not there.
    if !theme.pack.built() {
        config.invoke::<Set>(&(ICONS.into(), packed(theme.pack.text())))?;
    }
    config.invoke::<Set>(&(THEME.into(), theme.value()))?;
    rd_service::connect(window::NAME)?.invoke::<window::Restyle>(&())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_setting_is_read_back_as_written() {
        for light in [false, true] {
            for &pack in Pack::BUILT {
                for &style in HomeStyle::ALL {
                    let theme = Theme::new(light, pack).with_style(style);
                    assert_eq!(Theme::named(Some(&theme.value())), theme);
                }
            }
        }
        let eased = LIGHT.with_large_text(true).with_contrast(true);
        assert_eq!(Theme::named(Some(&eased.value())), eased);
        assert_eq!(eased.with_light(false).with_light(true), eased);
        assert_eq!(Theme::named(Some("light")), LIGHT);
        assert_eq!(Theme::named(Some("x:y")), DARK);
        assert_eq!(Theme::named(None), DARK);
    }

    const SEA: Palette = Palette {
        accent: 0x3F_B8C4,
        top: 0x04_141C,
        bottom: 0x02_0A10,
        warm: 0x15_525F,
        cool: 0x23_345C,
    };

    #[test]
    fn a_themes_own_colours_are_kept_in_the_setting() {
        let sea = DARK.with_palette(SEA).unwrap().with_large_text(true);
        assert!(
            sea.value()
                .contains(":paint=3fb8c4.04141c.020a10.15525f.23345c")
        );
        assert_eq!(Theme::named(Some(&sea.value())), sea);
        assert_eq!(sea.with_contrast(true).palette(), SEA);
    }

    #[test]
    fn a_typeface_is_kept_in_the_setting() {
        let serif = DARK.with_font(Typeface::Plex);
        assert_eq!(serif.value(), "dark:orbit:ribbon:font=plex");
        assert_eq!(Theme::named(Some(&serif.value())), serif);
        assert_eq!(serif.with_light(true).font, Typeface::Plex);
        assert_eq!(Theme::named(Some("dark:orbit:ribbon:font=comic")), DARK);
    }

    #[test]
    fn a_file_survives_being_a_setting() {
        let file = "name = \"a\\nb\"\n# c\\d\n[symbols]";
        assert!(!packed(file).contains('\n'));
        assert_eq!(unpacked(&packed(file)), file);
    }

    #[test]
    fn colours_nothing_reads_on_are_refused() {
        let white = Palette {
            top: 0xFF_FFFF,
            ..SEA
        };
        assert_eq!(DARK.with_palette(white), Err(Unreadable::Text));
        let faint = Palette {
            accent: 0x10_2030,
            ..SEA
        };
        assert_eq!(DARK.with_palette(faint), Err(Unreadable::Accent));
        let glare = Palette {
            warm: 0xFF_FFFF,
            ..SEA
        };
        assert!(DARK.with_palette(glare).is_err());
        let written = "dark:orbit:ribbon:paint=102030.ffffff.ffffff.000000.000000";
        assert_eq!(Theme::named(Some(written)), DARK);
    }

    #[test]
    fn the_systems_own_colours_pass_its_rules() {
        for theme in [DARK, LIGHT] {
            assert_eq!(theme.with_palette(theme.palette()), Ok(theme));
        }
    }

    #[test]
    fn text_on_a_light_accent_is_dark() {
        let lime = Palette {
            accent: 0xC8_F050,
            ..SEA
        };
        assert_eq!(DARK.with_palette(lime).unwrap().on_accent, INK);
    }
}
