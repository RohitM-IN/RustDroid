//! What stands for one application.

use super::pack::{self, Shape};
use super::{APP_ICON, Glyph, Pack, is_icon_name};
use std::collections::{BTreeSet, HashMap};
use std::hash::{Hash, Hasher};
use std::path::Path;
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

/// Where packages are installed.
const INSTALLED: &str = "/data/apps";

/// For initials.
pub(super) const COLOURS: [u32; 6] = [
    0xD9_5B35, 0x2F_9E6B, 0x2F_7DD1, 0xC2_417A, 0x7C_5CD6, 0x3B_8C8C,
];

/// What stands for one application.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AppIcon {
    /// What its manifest asks for that is not a symbol of the system's: a pack may draw it.
    pub name: Option<&'static str>,
    /// Without this, or a pack's drawing of `name`, its initial is drawn.
    pub glyph: Option<Glyph>,
    /// The drawing its package carries.
    pub own: Option<Own>,
    pub colour: u32,
}

/// An application's own drawing. Each is held once, so one is another only if it is the same.
#[derive(Debug, Clone, Copy)]
pub struct Own(pub(super) &'static [Shape]);

impl PartialEq for Own {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.0, other.0)
    }
}

impl Eq for Own {}

impl Hash for Own {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.as_ptr().hash(state);
    }
}

impl AppIcon {
    /// For the application `id`, whose manifest names `icon`, which may be empty.
    pub fn of(id: &str, icon: &str) -> Self {
        Self::installed(Path::new(INSTALLED), id, icon)
    }

    pub(super) fn installed(apps: &Path, id: &str, icon: &str) -> Self {
        let glyph = Glyph::named(icon);
        let colour = glyph.map_or_else(
            || COLOURS[id.bytes().map(usize::from).sum::<usize>() % COLOURS.len()],
            Glyph::colour,
        );
        let name = (glyph.is_none() && is_icon_name(icon)).then(|| kept(icon));
        Self {
            name,
            glyph,
            own: own(apps, id),
            colour,
        }
    }

    /// What `pack` draws for what is asked for, so that changing packs changes it; or else the
    /// application's own drawing; or else the system's symbol.
    pub(super) fn shapes(self, pack: Pack) -> Option<&'static [Shape]> {
        let asked = self.glyph.map(Glyph::name).or(self.name);
        asked
            .and_then(|name| pack.own(name))
            .or_else(|| self.own.map(|own| own.0))
            .or_else(|| self.glyph.map(|glyph| pack.shapes(glyph)))
    }
}

/// The drawing the installed package of `id` carries. A file is read again only once it has
/// changed, as screens ask each time they are drawn.
fn own(apps: &Path, id: &str) -> Option<Own> {
    type Read = (SystemTime, u64, Option<Own>);
    static READ: Mutex<Option<HashMap<std::path::PathBuf, Read>>> = Mutex::new(None);
    static DRAWN: Mutex<Option<HashMap<String, Own>>> = Mutex::new(None);
    if id.is_empty() || id.starts_with('.') || id.contains('/') {
        return None;
    }
    let path = apps.join(id).join("assets").join(APP_ICON);
    let found = std::fs::metadata(&path).ok()?;
    let as_it_is = (found.modified().ok()?, found.len());
    let mut read = READ.lock().unwrap_or_else(PoisonError::into_inner);
    let read = read.get_or_insert_default();
    if let Some(&(when, length, own)) = read.get(&path)
        && (when, length) == as_it_is
    {
        return own;
    }
    let text = std::fs::read_to_string(&path).ok()?;
    let mut drawn = DRAWN.lock().unwrap_or_else(PoisonError::into_inner);
    let drawn = drawn.get_or_insert_default();
    let own = drawn.get(&text).copied().or_else(|| {
        let shapes = pack::drawing(&text)
            .inspect_err(|why| println!("[ICONS] cannot use the icon of {id}: {why}"))
            .ok()?;
        let own = Own(Vec::leak(shapes));
        drawn.insert(text.clone(), own);
        Some(own)
    });
    read.insert(path, (as_it_is.0, as_it_is.1, own));
    own
}

/// `name` for as long as the program runs, once: there are only so many applications.
fn kept(name: &str) -> &'static str {
    static NAMES: Mutex<BTreeSet<&str>> = Mutex::new(BTreeSet::new());
    let mut names = NAMES.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(found) = names.get(name) {
        return found;
    }
    let name = Box::leak(name.into());
    names.insert(name);
    name
}
