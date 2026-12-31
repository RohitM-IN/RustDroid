//! Theme files and where they come from. A theme is data only: five colours, an icon pack and a
//! home style. Anything more, and colours nothing could be read on, is refused.

use rd_ui::Typeface;
use rd_ui::icons::Pack;
use rd_ui::theme::{self, HomeStyle, Palette, Theme};
use serde::Deserialize;
use std::fs;
use std::path::Path;

/// A theme file is a few lines; a larger one is something else.
pub const FILE_LIMIT: usize = 4096;
/// The most themes kept or listed.
pub const MOST: usize = 64;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    name: String,
    author: String,
    #[serde(default)]
    about: String,
    mode: String,
    accent: String,
    background: [String; 2],
    glow: [String; 2],
    icons: String,
    home: String,
    #[serde(default)]
    font: Option<String>,
}

/// Where a theme is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// Part of the system.
    Built,
    /// Downloaded to this device.
    Saved,
    /// Only in the store so far.
    Store,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// Its file's name, without the ending.
    pub id: String,
    pub name: String,
    pub author: String,
    pub about: String,
    pub look: Theme,
    pub source: Source,
    /// The file as it was read, to be saved as it is.
    pub text: String,
}

/// Whether `id` may be a file's name: no path can be spelt with these.
pub fn is_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 32
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn short(what: &str, text: &str, most: usize) -> Result<(), String> {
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

/// The theme a file describes.
pub fn parse(id: &str, text: &str, source: Source) -> Result<Entry, String> {
    if !is_id(id) {
        return Err(format!("`{id}` is not a theme's name"));
    }
    if text.len() > FILE_LIMIT {
        return Err("the file is too large".into());
    }
    let file: File = toml::from_str(text).map_err(|error| error.message().to_owned())?;
    if file.name.trim().is_empty() {
        return Err("it has no name".into());
    }
    short("name", &file.name, 20)?;
    short("author", &file.author, 32)?;
    short("about", &file.about, 48)?;
    let light = match file.mode.as_str() {
        "dark" => false,
        "light" => true,
        other => return Err(format!("mode is dark or light, not `{other}`")),
    };
    let pack = Pack::named(&file.icons).ok_or_else(|| format!("no icons `{}`", file.icons))?;
    let style =
        HomeStyle::named(&file.home).ok_or_else(|| format!("no home style `{}`", file.home))?;
    let face = match &file.font {
        Some(name) => Typeface::named(name).ok_or_else(|| format!("no font `{name}`"))?,
        None => Typeface::default(),
    };
    let [top, bottom] = &file.background;
    let [warm, cool] = &file.glow;
    let palette = Palette {
        accent: colour(&file.accent)?,
        top: colour(top)?,
        bottom: colour(bottom)?,
        warm: colour(warm)?,
        cool: colour(cool)?,
    };
    let look = Theme::new(light, pack)
        .with_style(style)
        .with_font(face)
        .with_palette(palette)
        .map_err(|why| why.to_string())?;
    Ok(Entry {
        id: id.to_owned(),
        name: file.name,
        author: file.author,
        about: file.about,
        look,
        source,
        text: text.to_owned(),
    })
}

/// The themes that are part of the system, the default first.
const BUILT: [(&str, &str); 4] = [
    ("midnight", include_str!("../themes/midnight.toml")),
    ("daylight", include_str!("../themes/daylight.toml")),
    ("neon", include_str!("../themes/neon.toml")),
    ("paper", include_str!("../themes/paper.toml")),
];

/// The themes on this device: the system's, then those downloaded to `folder`. A file that
/// cannot be used is left out and said.
pub fn installed(folder: &Path) -> Vec<Entry> {
    let mut found: Vec<Entry> = BUILT
        .iter()
        .filter_map(|(id, text)| parse(id, text, Source::Built).ok())
        .collect();
    let mut files: Vec<_> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.extension().is_some_and(|e| e == "toml"))
        .collect();
    files.sort();
    for path in files.into_iter().take(MOST) {
        let Some(id) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        if found.iter().any(|entry| entry.id == id) {
            continue;
        }
        let read = fs::metadata(&path)
            .ok()
            .filter(|m| m.len() <= FILE_LIMIT as u64)
            .and_then(|_| fs::read_to_string(&path).ok())
            .ok_or_else(|| "it cannot be read".to_owned())
            .and_then(|text| parse(id, &text, Source::Saved));
        match read {
            Ok(entry) => found.push(entry),
            Err(why) => println!("[THEMES] left out {id}: {why}"),
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use rd_ui::theme::DARK;

    const LAGOON: &str = include_str!("../../../themes/store/lagoon.toml");

    #[test]
    fn every_theme_that_ships_is_accepted() {
        for (id, text) in BUILT {
            let read = parse(id, text, Source::Built);
            assert!(read.is_ok(), "{id}: {read:?}");
        }
        let built = installed(Path::new("/nowhere"));
        assert_eq!(built.len(), BUILT.len());
        assert_eq!(built[0].look, DARK);
        let store = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../themes/store");
        for file in fs::read_dir(store).unwrap() {
            let path = file.unwrap().path();
            let id = path.file_stem().unwrap().to_str().unwrap();
            if id != "index" {
                let text = fs::read_to_string(&path).unwrap();
                let read = parse(id, &text, Source::Store);
                assert!(read.is_ok(), "{id}: {read:?}");
            }
        }
    }

    #[test]
    fn a_file_that_breaks_the_rules_is_refused() {
        let why = |text: &str| parse("x", text, Source::Store).unwrap_err();
        assert!(why(&LAGOON.replace("#04141C", "#ffffff")).contains("read"));
        assert!(why(&LAGOON.replace("\"line\"", "\"gold\"")).contains("icons"));
        assert!(why(&format!("{LAGOON}\nrun = \"rm\"")).contains("unknown field"));
        assert!(why(&format!("{LAGOON}#{}", "x".repeat(FILE_LIMIT))).contains("large"));
        assert!(parse("../x", LAGOON, Source::Store).is_err());
    }
}
