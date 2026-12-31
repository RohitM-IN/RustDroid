//! What applications there are to show.

use super::system::installed;
use rd_interfaces::apps::{App, BROWSER, BROWSER_PROGRAM, SETTINGS, THEMES};
use rd_interfaces::packages;
use rd_service::Error;

/// Applications of the system image listed after the others.
const LATER: [&str; 5] = [
    "com.rustdroid.calculator",
    "com.rustdroid.clock",
    "com.rustdroid.files",
    "com.rustdroid.notes",
    "com.rustdroid.music",
];

fn entry(a: packages::Installed) -> App {
    App {
        id: a.id,
        name: a.name,
        icon: a.icon,
        removable: !a.system,
    }
}

/// Every application, in the order they are shown.
pub(super) fn all() -> Result<Vec<App>, Error> {
    let settings = App {
        id: SETTINGS.into(),
        name: "Settings".into(),
        icon: "settings".into(),
        removable: false,
    };
    let themes = App {
        id: THEMES.into(),
        name: "Themes".into(),
        icon: "themes".into(),
        removable: false,
    };
    let (mut later, others): (Vec<_>, Vec<_>) = installed()?
        .into_iter()
        // A package of looks has nothing to open.
        .filter(|a| !a.looks_only)
        .map(entry)
        .partition(|a| LATER.contains(&a.id.as_str()));
    // In the order of `LATER`, so that one added does not move the others.
    later.sort_by_key(|a| LATER.iter().position(|&id| id == a.id));
    // The dock takes the first few. Those in `LATER` stay out of it.
    let all = std::iter::once(settings).chain(others);
    let browser = std::path::Path::new(BROWSER_PROGRAM).exists().then(|| App {
        id: BROWSER.into(),
        name: "Browser".into(),
        icon: "browser".into(),
        removable: false,
    });
    Ok(all.chain([themes]).chain(later).chain(browser).collect())
}

/// The installed applications that pass `takes`, leaving out the one that is asking.
fn takers(from: Option<&str>, takes: impl Fn(&packages::Installed) -> bool) -> Vec<App> {
    let others = |a: &packages::Installed| from != Some(a.id.as_str()) && takes(a);
    let found = installed().inspect_err(|e| println!("[APPS] cannot list: {e}"));
    let found = found.unwrap_or_default().into_iter();
    found.filter(others).map(entry).collect()
}

/// Those that take text.
pub(super) fn text_targets(from: Option<&str>) -> Vec<App> {
    takers(from, |a| a.takes_text)
}

/// Those that can open a shared file for `from`. Nobody, unless `from` reads the shared files
/// itself: it must not pass on what it cannot see.
pub(super) fn file_targets(from: Option<&str>) -> Vec<App> {
    let shares = installed().is_ok_and(|all| {
        all.iter()
            .any(|a| a.shared_files && from == Some(a.id.as_str()))
    });
    if !shares {
        return Vec::new();
    }
    takers(from, |a| a.takes_files && a.shared_files)
}
