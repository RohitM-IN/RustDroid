//! The `apps` interface.

use super::*;
use crate::ids;

pub const NAME: &str = "rustdroid.apps";

/// Settings, which is part of the system and listed with the installed applications.
pub const SETTINGS: &str = "settings";
pub const THEMES: &str = "themes";
/// The web browser, listed only where it has been put on the device.
pub const BROWSER: &str = "browser";
/// Where it is put: a disk of its own, as it needs shared libraries the image does not have.
pub const BROWSER_PROGRAM: &str = "/opt/browser/browser";
/// The one application that may show over the lock screen, to ring an alarm.
pub const CLOCK: &str = "com.rustdroid.clock";

/// The most an application may keep of what it was showing.
pub const STATE: usize = 16 * 1024;

/// The user of an application that is part of the system.
pub fn system_uid(id: &str) -> Option<u32> {
    match id {
        SETTINGS => Some(ids::SETTINGS),
        THEMES => Some(ids::THEMES),
        BROWSER => Some(ids::BROWSER),
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct App {
    pub id: String,
    pub name: String,
    /// As in its manifest; empty for none.
    pub icon: String,
    /// Whether the user may uninstall it.
    pub removable: bool,
}

/// A file an application has been opened on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Opening {
    /// Its name, with no folder.
    pub name: String,
    /// Where it is, if both applications read shared files. If not, ask for a copy of it
    /// with `CopyFile`.
    pub path: Option<String>,
}

/// An application used lately.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecentApp {
    pub app: App,
    /// The user it runs as, or 0 if it is no longer running.
    pub uid: u32,
}

methods!("rustdroid.apps" version 15 {
    Open = 0 (String) -> ();
    Home = 1 (()) -> ();
    List = 2 (()) -> Vec<App>;
    // The application on screen.
    Current = 3 (()) -> Option<String>;
    // Force stop.
    Stop = 4 (String) -> ();
    // The bytes an application takes: itself, and what it has saved.
    Size = 5 (String) -> (u64, u64);
    // Opens an application on a file: its ID and the file's path, with the file itself sent
    // with the call. Only to one that `FileTargets` lists.
    OpenFile = 6 ((String, String)) -> ();
    // The file the application on screen was opened on, once.
    TakeFile = 7 (()) -> Option<Opening>;
    // Keeps what the calling application was showing, until it is next started. Empty keeps
    // nothing.
    SaveState = 8 (Vec<u8>) -> ();
    // What the calling application last kept, once.
    TakeState = 9 (()) -> Option<Vec<u8>>;
    // The applications the one on screen may hand text to.
    TextTargets = 10 (()) -> Vec<App>;
    // Opens one of them on the text: its ID and the text, at most `STATE` bytes.
    SendText = 11 ((String, String)) -> ();
    // The text the application on screen was opened on, once.
    TakeText = 12 (()) -> Option<String>;
    // The applications the one on screen may open a file of this name with.
    FileTargets = 13 (String) -> Vec<App>;
    // Lets the calling application lie over the lock screen, or ends that. Only the Clock
    // that came with the system, while on screen, may.
    OverLock = 14 (bool) -> ();
    // Starts an application without showing it, for work it left. Only the time service may.
    Run = 15 (String) -> ();
    // Whether the calling application is the one on screen.
    OnScreen = 16 (()) -> bool;
    // The applications used lately, the last one first.
    Recent = 17 (()) -> Vec<RecentApp>;
    // Takes one off that list, as the user does, and ends it. Unlike `Stop`, its alarms stay.
    Forget = 18 (String) -> ();
    // Copies the file `TakeFile` gave with no path into the empty file sent with the call.
    CopyFile = 19 (()) -> ();
    // The application the one on screen always opens files such as this with, if the user
    // has chosen one. By the file's name.
    DefaultFor = 20 (String) -> Option<String>;
    // Keeps that choice: the ID of one `FileTargets` lists, and the file's name.
    SetDefault = 21 ((String, String)) -> ();
    // Factory reset: everything on the device is erased, and it restarts. The SD card is left
    // alone. Only Settings may.
    Erase = 22 (()) -> ();
});
