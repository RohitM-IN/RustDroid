//! User IDs of the system services. Applications will start at [`ids::FIRST_APP`].

/// Primary group of every system service; it may create sockets in the runtime directory.
pub const SERVICE_GROUP: u32 = 900;
pub const MANAGER: u32 = 900;
pub const LOG: u32 = 901;
pub const CONFIG: u32 = 902;
pub const EVENTS: u32 = 903;
pub const HELLO: u32 = 904;
pub const PROBE: u32 = 905;
pub const COMPOSITOR: u32 = 906;
pub const STORAGE: u32 = 908;
pub const NETWORK: u32 = 909;
pub const LAUNCHER: u32 = 910;
pub const SETTINGS: u32 = 911;
pub const PACKAGES: u32 = 912;
pub const APPS: u32 = 913;
pub const BAR: u32 = 914;
pub const PERMISSIONS: u32 = 915;
pub const DIALOG: u32 = 916;
pub const THEMES: u32 = 917;
pub const HEALTH: u32 = 918;
pub const AUDIO: u32 = 919;
pub const INDEX: u32 = 920;
pub const TIME: u32 = 921;
pub const LOCK: u32 = 922;
pub const NOTIFICATIONS: u32 = 923;
pub const KEYBOARD: u32 = 924;
pub const BROWSER: u32 = 925;
pub const POWER: u32 = 926;
pub const SENSORS: u32 = 927;
pub const MEDIA: u32 = 928;
pub const PICKER: u32 = 929;
pub const DOWNLOADS: u32 = 930;
pub const DEBUG: u32 = 931;
/// The group of the folder applications share.
pub const SHARED_FILES: u32 = 950;
/// Applications that are part of the system: always running, and only shown or hidden.
pub const SYSTEM_APPS: [u32; 3] = [SETTINGS, THEMES, BROWSER];
pub const FIRST_APP: u32 = 10_000;
/// Installed applications start here; those below are shipped with the system.
pub const FIRST_INSTALLED: u32 = 10_100;
/// Whether a user is part of the system, and may call what is kept from applications. The browser
/// is shipped with the system but is not: it runs whatever pages from anywhere make of it.
pub fn is_system(uid: u32) -> bool {
    uid == 0 || ((MANAGER..1000).contains(&uid) && uid != BROWSER)
}

/// The only user, besides root, that may register a service name.
pub fn owner(name: &str) -> Option<u32> {
    match name {
        super::log::NAME => Some(LOG),
        super::audio::NAME => Some(AUDIO),
        super::index::NAME => Some(INDEX),
        super::media::NAME => Some(MEDIA),
        super::config::NAME => Some(CONFIG),
        super::events::NAME => Some(EVENTS),
        super::hello::NAME => Some(HELLO),
        super::window::NAME => Some(COMPOSITOR),
        super::storage::NAME => Some(STORAGE),
        super::network::NAME => Some(NETWORK),
        super::power::NAME => Some(POWER),
        super::sensors::NAME => Some(SENSORS),
        super::packages::NAME => Some(PACKAGES),
        super::apps::NAME => Some(APPS),
        super::time::NAME => Some(TIME),
        super::lock::NAME => Some(LOCK),
        super::notifications::NAME => Some(NOTIFICATIONS),
        super::permissions::NAME => Some(PERMISSIONS),
        super::picker::NAME => Some(PICKER),
        super::downloads::NAME => Some(DOWNLOADS),
        _ => None,
    }
}

#[cfg(test)]
mod system_tests {
    use super::*;

    #[test]
    fn the_browser_and_applications_are_not_the_system() {
        assert!(is_system(0) && is_system(SETTINGS) && is_system(MEDIA));
        assert!(!is_system(BROWSER) && !is_system(FIRST_APP) && !is_system(FIRST_INSTALLED));
    }
}
