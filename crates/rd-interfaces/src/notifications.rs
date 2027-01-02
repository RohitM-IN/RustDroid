//! The `notifications` interface: telling the user something while the application is not on
//! screen. An application posts and cancels its own; the rest is for the system.

use super::*;

pub const NAME: &str = "rustdroid.notifications";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Notification {
    /// The application's ID and name, as the service knows them, not as it says.
    pub app: String,
    pub name: String,
    pub uid: u32,
    /// The application's own number for it.
    pub id: u32,
    pub title: String,
    pub text: String,
    /// It tells of something still going on, which its cross stops rather than dismisses.
    pub ongoing: bool,
    /// How far that has got, of 100.
    pub progress: Option<u8>,
    /// What its buttons say. Pressing one opens the application and tells it which.
    pub actions: Vec<String>,
}

/// The most buttons a notification has.
pub const ACTIONS: usize = 3;

methods!("rustdroid.notifications" version 3 {
    // Shows one, replacing the caller's of the same ID: the ID, the title and the text.
    Post = 0 ((u32, String, String)) -> ();
    // Takes back the caller's own.
    Cancel = 1 (u32) -> ();
    // All there are, newest first.
    List = 2 (()) -> Vec<Notification>;
    // Takes away the one with this user and ID, as the user does.
    Dismiss = 3 ((u32, u32)) -> ();
    // Turns an application's off, or on again.
    Block = 4 ((String, bool)) -> ();
    Blocked = 5 (String) -> bool;
    // A number that differs after every change. Subscribed to.
    Watch = 6 (()) -> u64;
    // The download service alone: one it shows for the application it downloads for.
    PostFor = 7 (Notification) -> ();
    // As `Post`, with buttons.
    PostWith = 8 ((u32, String, String, Vec<String>)) -> ();
    // The user pressed a button: of the one with this user and ID, which takes it away.
    Act = 9 ((u32, u32, u8)) -> ();
    // The buttons pressed on the caller's own since it last asked: the ID and which.
    TakeActions = 10 (()) -> Vec<(u32, u8)>;
});
