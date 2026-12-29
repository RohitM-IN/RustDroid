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

/// The installed applications that take text, leaving out the one that has it.
pub(super) fn text_targets(from: Option<&str>) -> Result<Vec<App>, Error> {
    let takers = installed()?.into_iter();
    Ok(takers
        .filter(|a| a.takes_text && from != Some(a.id.as_str()))
        .map(entry)
        .collect())
}
