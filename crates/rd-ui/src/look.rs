//! The `.rdtheme` file: one small piece of data that holds a theme, an icon pack or both. It
//! has no code. It is imported by itself, fetched from a store or carried by a package, and
//! whichever way it comes it is read here.

use crate::Typeface;
use crate::icons::{self, Pack};
use crate::theme::{self, HomeStyle, Palette, Theme};
use serde::Deserialize;

/// What the name of such a file ends with.
pub const ENDING: &str = "rdtheme";
/// The largest one may be.
pub const LOOK_LIMIT: usize = 8 << 20;
/// Where the applied icon pack is kept, for every program to read.
pub const APPLIED_FOLDER: &str = "/data/rd-looks";
/// Where a sandboxed application sees it.
pub(crate) const LENT_FOLDER: &str = "/looks";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    name: String,
    author: String,
    #[serde(default)]
    about: String,
    theme: Option<ThemeSection>,
    icons: Option<icons::Section>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ThemeSection {
    mode: String,
    accent: String,
    background: [String; 2],
    glow: [String; 2],
    /// A pack by name. Without it, the file's own if it has one, or the system's first.
    icons: Option<String>,
    home: String,
    font: Option<String>,
}

/// A file as read and found fit.
#[derive(Debug)]
pub struct Look {
    pub id: String,
    pub name: String,
    pub author: String,
    pub about: String,
    theme: Option<(Theme, Option<String>)>,
    pub(crate) icons: Option<icons::Drawn>,
}

impl Look {
    pub fn has_theme(&self) -> bool {
        self.theme.is_some()
    }

    pub fn has_icons(&self) -> bool {
        self.icons.is_some()
    }

    /// The theme, with its icons. `None` if the file has no theme; an error if it asks for a
    /// pack that is not here.
    pub fn theme(&self) -> Option<Result<Theme, String>> {
        let (theme, named) = self.theme.as_ref()?;
        let own = self.icons.is_some().then_some(self.id.as_str());
        let id = named.as_deref().or(own).unwrap_or("orbit");
        let pack = Pack::named(id).ok_or_else(|| format!("it needs the icons `{id}`"));
        Some(pack.map(|pack| theme.with_pack(pack)))
    }
}

/// Whether `id` may be a file's name: no path can be spelt with these.
pub fn is_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 32
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn line_of(what: &str, text: &str, most: usize) -> Result<(), String> {
    if text.chars().count() > most || text.chars().any(char::is_control) {
        return Err(format!("{what} must be one line of at most {most} letters"));
    }
    Ok(())
}

fn colour(written: &str) -> Result<u32, String> {
    written
        .strip_prefix('#')
        .and_then(theme::colour)
        .ok_or_else(|| format!("`{written}` is not a colour such as #1b6a7a"))
}

fn themed(section: ThemeSection) -> Result<(Theme, Option<String>), String> {
    let light = match section.mode.as_str() {
        "dark" => false,
        "light" => true,
        other => return Err(format!("mode is dark or light, not `{other}`")),
    };
    let style = HomeStyle::named(&section.home)
        .ok_or_else(|| format!("no home style `{}`", section.home))?;
    let face = match &section.font {
        Some(name) => Typeface::named(name).ok_or_else(|| format!("no font `{name}`"))?,
        None => Typeface::default(),
    };
    if let Some(icons) = &section.icons
        && !is_id(icons)
    {
        return Err(format!("`{icons}` is not a pack's name"));
    }
    let [top, bottom] = &section.background;
    let [warm, cool] = &section.glow;
    let palette = Palette {
        accent: colour(&section.accent)?,
        top: colour(top)?,
        bottom: colour(bottom)?,
        warm: colour(warm)?,
        cool: colour(cool)?,
    };
    let theme = Theme::new(light, Pack::ORBIT)
        .with_style(style)
        .with_font(face)
        .with_palette(palette)
        .map_err(|why| why.to_string())?;
    Ok((theme, section.icons))
}

/// As [`parse`], but for the system's own packs, whose symbols are the system's.
pub(crate) fn read(id: &str, text: &str) -> Result<Look, String> {
    if !is_id(id) {
        return Err(format!("`{id}` is not a file's name"));
    }
    if text.len() > LOOK_LIMIT {
        return Err("the file is too large".into());
    }
    let file: File = toml::from_str(text).map_err(|error| error.message().to_owned())?;
    if file.name.trim().is_empty() {
        return Err("it has no name".into());
    }
    line_of("name", &file.name, 20)?;
    line_of("author", &file.author, 32)?;
    line_of("about", &file.about, 48)?;
    if file.theme.is_none() && file.icons.is_none() {
        return Err("it has neither a theme nor icons".into());
    }
    Ok(Look {
        id: id.to_owned(),
        name: file.name,
        author: file.author,
        about: file.about,
        theme: file.theme.map(themed).transpose()?,
        icons: file.icons.map(icons::Section::draw).transpose()?,
    })
}

/// What a file describes, if it keeps the rules. An icon pack must draw every icon in
/// [`icons::REQUIRED`].
pub fn parse(id: &str, text: &str) -> Result<Look, String> {
    let look = read(id, text)?;
    if let Some(icons) = &look.icons {
        let missing = icons.missing();
        if !missing.is_empty() {
            return Err(format!("it has no icon for: {}", missing.join(", ")));
        }
    }
    Ok(look)
}
