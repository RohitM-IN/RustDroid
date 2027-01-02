//! The `config` interface.

use super::*;

pub const NAME: &str = "rustdroid.config";

/// `dark` or `light`. Applications may read it, so that they can match.
pub const THEME: &str = "ui.theme";
/// Minutes the local time is ahead of UTC. Applications may read it too.
pub const TIME_OFFSET: &str = "time.offset";
/// `off` if the clock is not to be set by the network.
pub const TIME_AUTOMATIC: &str = "time.automatic";
/// `on` while the developer tool may be used.
pub const DEBUGGING: &str = "debug.bridge";
/// The IDs of the applications put in the dock, in order, separated by commas.
pub const DOCK: &str = "home.dock";
/// The page Settings goes to when it is next shown; empty for none.
pub const SETTINGS_ROUTE: &str = "settings.route";

/// How bright the screen is, in percent. Full if unset.
pub const BRIGHTNESS: &str = "screen.brightness";

/// Whether notifications make no sound, and whether they are also not to pop up: "on" if so.
pub const MUTED: &str = "notifications.muted";
pub const DO_NOT_DISTURB: &str = "notifications.disturb";

/// "yes" once setup has been finished, and the country or region chosen in it.
pub const SETUP_DONE: &str = "setup.done";
pub const REGION: &str = "device.region";

/// The applications files are opened with without asking.
pub const DEFAULT_APPS: &str = "apps.defaults";

/// That files with this ending, opened from one application, go to another. Each sender has
/// its own, so that no application can decide who is given another's files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefaultApp {
    pub from: String,
    pub ending: String,
    pub to: String,
}

impl DefaultApp {
    /// Those kept as `text`, the value of [`DEFAULT_APPS`].
    pub fn read(text: &str) -> Vec<Self> {
        let line = |line: &str| {
            let mut words = line.split(' ');
            let mut word = || words.next().filter(|w| !w.is_empty()).map(str::to_owned);
            Some(Self {
                from: word()?,
                ending: word()?,
                to: word()?,
            })
        };
        text.split(';').filter_map(line).collect()
    }

    /// The value of [`DEFAULT_APPS`] that keeps these. One line, as a setting must be, and
    /// short enough for one: the oldest are let go.
    pub fn write(all: &[Self]) -> String {
        let one = |d: &Self| format!("{} {} {}", d.from, d.ending, d.to);
        let mut kept: Vec<_> = all.iter().map(one).collect();
        let mut text = kept.join(";");
        while text.len() > 1024 {
            kept.remove(0);
            text = kept.join(";");
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use super::DefaultApp;

    #[test]
    fn default_apps_are_read_as_written() {
        let one = |ending: &str| DefaultApp {
            from: "a.a".into(),
            ending: ending.into(),
            to: "b.b".into(),
        };
        let all = [one("txt"), one("bmp")];
        let text = DefaultApp::write(&all);
        assert!(!text.chars().any(char::is_control));
        assert_eq!(DefaultApp::read(&text), all);
        assert_eq!(DefaultApp::read(""), []);
        let many: Vec<_> = (0..200).map(|n| one(&n.to_string())).collect();
        let text = DefaultApp::write(&many);
        assert!(text.len() <= 1024);
        assert_eq!(DefaultApp::read(&text).last(), many.last());
    }
}

methods!("rustdroid.config" version 1 {
    Get = 0 (String) -> Option<String>;
    Set = 1 ((String, String)) -> ();
    // Subscribes to a version that differs after anything is set.
    Watch = 2 (()) -> u64;
});
