//! Windows. Served by the compositor, which owns the screen and the input devices.

use super::*;
use crate::device::{profile, sized};

pub const NAME: &str = "rustdroid.window";

/// Where a surface is on screen. Its buffers have this size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Placement {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl Placement {
    /// The part two areas share.
    pub fn intersect(&self, other: &Self) -> Option<Self> {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        let right = (self.x.saturating_add(self.width)).min(other.x.saturating_add(other.width));
        let bottom = (self.y.saturating_add(self.height)).min(other.y.saturating_add(other.height));
        (right > x && bottom > y).then(|| Self {
            x,
            y,
            width: right - x,
            height: bottom - y,
        })
    }
}

/// What a finger on a touch screen just did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    Down,
    Move,
    Up,
}

/// What the on-screen keyboard types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Typed {
    Char(char),
    Delete,
    Enter,
    /// Put the text being typed on the clipboard.
    Copy,
    /// Type what is on the clipboard.
    Paste,
    /// Put what is selected on the clipboard, and take it out.
    Cut,
}

/// Which keys the keyboard shows, for what is being typed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Keys {
    #[default]
    Text,
    /// Digits, a point and a minus.
    Number,
    /// Text, with `@` at hand.
    Email,
    /// Text, with Enter saying that it searches.
    Search,
    /// Text, with Enter saying that it sends.
    Send,
}

/// Input reaches only the surface it is meant for. Variant order is part of the wire format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Event {
    Focus {
        surface: u32,
        focused: bool,
    },
    /// The pointer or a finger, relative to the surface. A release may be outside it.
    Button {
        surface: u32,
        x: i32,
        y: i32,
        pressed: bool,
    },
    /// A keyboard key. `value` is 0 released, 1 pressed, 2 repeating.
    Key {
        surface: u32,
        code: u16,
        value: i32,
    },
    /// The pointer moving while pressed on the surface. A client that lags misses positions.
    Motion {
        surface: u32,
        x: i32,
        y: i32,
    },
    /// The surface came onto the screen or left it.
    Visible {
        surface: u32,
        visible: bool,
    },
    /// The theme changed.
    Restyle {
        surface: u32,
    },
    /// The user swiped in from a side of the screen, to go back.
    Back {
        surface: u32,
    },
    /// A further finger on a touch screen, while or after another was down. The first is
    /// reported as `Button` and `Motion`.
    Finger {
        surface: u32,
        finger: u8,
        x: i32,
        y: i32,
        phase: Phase,
    },
    /// A key of the on-screen keyboard, for the surface that asked for it.
    Typed {
        surface: u32,
        typed: Typed,
    },
    /// What the keyboard is to show. Only the keyboard hears it.
    Layout {
        surface: u32,
        keys: Keys,
    },
    /// A key that works what is playing. Only the system bar hears it, as with volume.
    Media {
        surface: u32,
        key: MediaKey,
    },
    /// The keys for a screenshot were pressed. Only the system bar hears it.
    Screenshot {
        surface: u32,
    },
    /// A volume key was pressed. Only the system bar hears it, whatever is on screen.
    Volume {
        surface: u32,
        up: bool,
    },
}

/// The status bar lies over the top of whatever is on screen; nothing to be read or tapped may
/// be that high.
/// A length of the profile, in pixels.
fn units(units: u32) -> u32 {
    (units as f32 * profile().scale).round() as u32
}

pub fn status_height() -> u32 {
    units(profile().status_bar)
}

/// The bottom of the screen belongs to the system bar, which covers whatever is there.
pub fn bar_height() -> u32 {
    units(profile().home_bar)
}

/// The on-screen keyboard lies just above the system bar and is this tall.
pub fn keyboard_height() -> u32 {
    units(profile().keyboard)
}

/// The keyboard's surface reaches this far above its keys, to show the one under a finger. It
/// is seen through there, and what is pressed there goes to what is beneath.
pub fn keyboard_headroom() -> u32 {
    sized(96)
}

/// The most characters the clipboard keeps.
pub const CLIPBOARD: usize = 4096;

/// The media keys of a keyboard or a headset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MediaKey {
    PlayPause,
    Next,
    Previous,
}

methods!("rustdroid.window" version 21 {
    // Screen width and height.
    Info = 0 (()) -> (u32, u32);
    Create = 1 (Placement) -> u32;
    // Shows an area of the surface, read from the buffer sent with the call.
    Commit = 2 ((u32, Placement)) -> ();
    Destroy = 3 (u32) -> ();
    // Every waiting event, oldest first. Waits a while if there is none.
    NextEvents = 4 (()) -> Vec<Event>;
    // Which application's surfaces are on screen. Only the application manager may say.
    SetForeground = 5 (Option<u32>) -> ();
    // As `NextEvents`, without waiting. For a client that is animating.
    Poll = 6 (()) -> Vec<Event>;
    // Tells every window that the theme changed. Only a system program may say.
    Restyle = 7 (()) -> ();
    // Whether everything has started and the home screen and bar are drawn. Only a system
    // program may ask.
    Ready = 8 (()) -> bool;
    // Draws a surface this many pixels below its place. Only a system program may.
    Shift = 9 ((u32, i32)) -> ();
    // Asks for the keyboard to type into a surface of the caller's, or lets it go.
    Typing = 10 ((u32, Option<Keys>)) -> ();
    // Types into the surface that asked. Only the keyboard may.
    Type = 11 (Typed) -> ();
    // Puts text on the clipboard. Only what is on screen and in use may.
    Copy = 12 (String) -> ();
    // What is on the clipboard, if anything. As for `Copy`.
    Paste = 13 (()) -> Option<String>;
    // Lets the application on screen, by its user, lie over the lock screen, or ends that.
    // Only the application manager may say.
    SetOverLock = 14 (Option<u32>) -> ();
    // Draws the application of this user, as it was last seen, at this size into the buffer
    // sent with the call. `false` if there is no picture of it. Only the system bar may.
    Snapshot = 15 ((u32, u32, u32)) -> bool;
    // How bright the screen is, in percent. Only the system bar may say.
    SetBrightness = 16 (u8) -> ();
    // How many pixels a finger swiping up to go home has come, which draws the application on
    // screen smaller and higher with it; zero puts it back. Only the system bar may say.
    Lift = 17 (u32) -> ();
    // Draws everything on screen, without the pointer or any dimming, into the buffer of the
    // screen's size sent with the call. Only the system bar may.
    Capture = 18 (()) -> ();
});
