//! Window management: surfaces, stacking, focus and input routing. No I/O, so it can be tested.

use rd_interfaces::window::{Event, Keys, Placement};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::Arc;

/// `BTN_LEFT`; a finger on a touch screen will report the same way.
const BUTTON: u16 = 272;
/// Keys below this are keyboard keys; above are mouse and tablet buttons.
const FIRST_BUTTON: u16 = 256;
const VOLUME_DOWN: u16 = 114;
const VOLUME_UP: u16 = 115;
const POWER: u16 = 116;
const PRINT_SCREEN: u16 = 99;
const NEXT_SONG: u16 = 163;
const PLAY_PAUSE: u16 = 164;
const PREVIOUS_SONG: u16 = 165;
const SURFACES_PER_USER: usize = 6;
const SURFACES: usize = 16;
/// Applications get fewer each, and together leave room for the system.
const SURFACES_PER_APP: usize = 2;
const APP_SURFACES: usize = 12;
/// A client that does not collect events loses the oldest.
const QUEUE: usize = 64;
/// With this many waiting, a client has fallen behind and intermediate positions are dropped.
const BACKLOG: usize = 16;
/// How close to a side a swipe back starts, and how far in it must go.
const EDGE: u32 = 24;
const BACK_AFTER: u32 = 80;

mod input;
mod motion;
mod stacking;
mod surfaces;
mod typing;

/// The process that created a surface, as the kernel reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Owner {
    pub pid: i32,
    pub uid: u32,
}

struct Surface {
    id: u32,
    owner: Owner,
    at: Placement,
    /// Empty until the first commit, and until then neither drawn nor clickable.
    pixels: Option<Arc<Vec<u8>>>,
    /// How far below its place it is drawn.
    shift: i32,
}

pub struct Manager {
    screen: (u32, u32),
    /// How much the screen is dimmed, of 255.
    dim: u8,
    background: u32,
    /// Surfaces of this user stay beneath all others.
    home: Option<u32>,
    /// Bottom first.
    surfaces: Vec<Surface>,
    last_id: u32,
    focus: Option<u32>,
    /// The surface that was pressed keeps the pointer until release.
    grab: Option<u32>,
    pointer: Option<(u16, u16)>,
    /// The position is a finger's, so no pointer is drawn.
    touching: bool,
    /// The fingers that are down, and the surface each began on.
    fingers: BTreeMap<u8, Option<u32>>,
    /// The finger that acts as the pointer: the one that came down first.
    primary: Option<u8>,
    /// The power button is down, which with volume down takes a screenshot.
    power: bool,
    /// Whether swiping in from a side goes back.
    back_gesture: bool,
    /// Where a finger landed at a side, while its press is kept back.
    edge: Option<(u32, u32)>,
    events: HashMap<Owner, VecDeque<Event>>,
    /// Surfaces of this user stay above all others.
    bar: Option<u32>,
    /// Surfaces of this user cover everything, the bar too, and take the keyboard.
    lock: Option<u32>,
    /// Surfaces of this user, an application that is ringing, lie over the lock screen.
    over_lock: Option<u32>,
    /// Surfaces of this user are the on-screen keyboard, shown while one is asked for.
    keyboard: Option<u32>,
    /// The surfaces that have asked for the keyboard.
    wanting: BTreeMap<u32, Keys>,
    /// Whether the keyboard is on screen.
    keyboard_up: bool,
    /// What the keyboard was last told to show.
    keyboard_keys: Keys,
    /// What was last copied. Not kept across a restart.
    clipboard: String,
    /// Surfaces of this user stay above every application.
    dialog: Option<u32>,
    /// Surfaces of this user, the file picker, are kept there too. Unlike the dialog's, they
    /// take the swipe back.
    picker: Option<u32>,
    /// Whether applications are shown only while in the foreground.
    managed: bool,
    foreground: Option<u32>,
    /// Areas of the screen changed since the last frame.
    damage: Vec<Placement>,
    /// Whether applications animate as they come and go.
    animated: bool,
    transitions: Vec<motion::Transition>,
    /// Where the home screen was last pressed, if nothing else has been since.
    pressed_home: Option<(u32, u32)>,
    /// Where on the home screen each application was opened from, by its user.
    origins: HashMap<u32, (u32, u32)>,
    /// How far a finger swiping up to go home has come.
    lift: u32,
}

impl Manager {
    pub fn new(width: u32, height: u32, background: u32) -> Self {
        Self {
            screen: (width, height),
            dim: 0,
            background,
            home: None,
            surfaces: Vec::new(),
            last_id: 0,
            focus: None,
            grab: None,
            pointer: None,
            touching: false,
            fingers: BTreeMap::new(),
            primary: None,
            power: false,
            back_gesture: false,
            edge: None,
            events: HashMap::new(),
            bar: None,
            lock: None,
            over_lock: None,
            keyboard: None,
            wanting: BTreeMap::new(),
            keyboard_up: false,
            keyboard_keys: Keys::Text,
            clipboard: String::new(),
            dialog: None,
            picker: None,
            managed: false,
            foreground: None,
            animated: false,
            transitions: Vec::new(),
            pressed_home: None,
            origins: HashMap::new(),
            lift: 0,
            damage: vec![Placement {
                x: 0,
                y: 0,
                width,
                height,
            }],
        }
    }

    /// Keeps the surfaces of the launcher's user at the bottom.
    pub fn with_home(mut self, uid: u32) -> Self {
        self.home = Some(uid);
        self
    }

    /// Makes swiping in from a side go back.
    pub fn with_back_gesture(mut self) -> Self {
        self.back_gesture = true;
        self
    }

    /// Keeps the surfaces of the system bar's user on top.
    pub fn with_bar(mut self, uid: u32) -> Self {
        self.bar = Some(uid);
        self
    }

    /// Keeps the surfaces of the lock screen's user above everything.
    pub fn with_lock(mut self, uid: u32) -> Self {
        self.lock = Some(uid);
        self
    }

    /// Shows the surfaces of the keyboard's user while a surface asks to be typed into.
    pub fn with_keyboard(mut self, uid: u32) -> Self {
        self.keyboard = Some(uid);
        self
    }

    /// Keeps the surfaces of the system dialog's user above applications.
    pub fn with_dialog(mut self, uid: u32) -> Self {
        self.dialog = Some(uid);
        self
    }

    /// Keeps the surfaces of the file picker's user above applications.
    pub fn with_picker(mut self, uid: u32) -> Self {
        self.picker = Some(uid);
        self
    }

    /// Hides applications, and settings, unless the foreground belongs to them.
    pub fn with_apps(mut self) -> Self {
        self.managed = true;
        self
    }

    pub fn screen(&self) -> (u32, u32) {
        self.screen
    }
}

#[cfg(test)]
mod tests;
