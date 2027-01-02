//! What the gallery remembers.

use crate::photo::Photo;
use rd_sdk::design::Date;

#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub(crate) enum Tab {
    #[default]
    Controls,
    Lists,
    Writing,
    Parts,
    Pictures,
    Screens,
    Long,
}

/// What takes the whole page, left with the back button.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Screen {
    Places,
    Floating,
    Form,
    Tools,
    Panes,
    Empty,
    Keys,
    French,
    Viewer,
    Ready,
}

/// Which dialog is up.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Ask {
    Reset,
    Menu,
    Name,
    Job,
    /// Dropped from the three dots.
    More,
    /// Dropped from the row of the size.
    Size,
    /// Says what another application opened the gallery on.
    Opened,
}

#[derive(Clone, PartialEq, Default)]
pub(crate) struct Gallery {
    pub(crate) tab: Tab,
    pub(crate) switched: bool,
    pub(crate) checked: bool,
    pub(crate) asking: Option<Ask>,
    pub(crate) presses: u32,
    pub(crate) sheet: bool,
    pub(crate) refreshing: bool,
    pub(crate) screen: Option<Screen>,
    pub(crate) detail: bool,
    pub(crate) place: usize,
    pub(crate) email: String,
    pub(crate) message: String,
    /// What was typed on the page with no box.
    pub(crate) raw: String,
    pub(crate) photo: Photo,
    pub(crate) zoom: u32,
    pub(crate) moved: (i32, i32),
    pub(crate) dragged: i32,
    pub(crate) picks: [bool; 2],
    pub(crate) volume: u32,
    pub(crate) size: u32,
    pub(crate) way: usize,
    /// Minutes from midnight.
    pub(crate) alarm: u32,
    pub(crate) date: Option<Date>,
    pub(crate) name: String,
    /// The name of the file opened here, and its bytes.
    pub(crate) got: (String, u64),
    pub(crate) text: String,
    pub(crate) number: String,
    pub(crate) query: String,
    pub(crate) month: Option<Date>,
    pub(crate) order: Option<[&'static str; 3]>,
    pub(crate) picked: usize,
    pub(crate) open: bool,
    pub(crate) secret: String,
    /// Which of the chips are on.
    pub(crate) chips: [bool; 4],
    /// The rows swiped away, as bits, and the last of them.
    pub(crate) gone: u32,
    pub(crate) last: Option<u32>,
}

pub(crate) const NAMES: [&str; 3] = ["First", "Second", "Third"];
pub(crate) const SIZES: [&str; 3] = ["Small", "Medium", "Large"];

pub(crate) const FIRST_DAY: Date = Date {
    year: 2027,
    month: 1,
    day: 1,
};

impl Gallery {
    pub(crate) fn day(&self) -> Date {
        self.date.unwrap_or(FIRST_DAY)
    }

    /// The month the calendar shows.
    pub(crate) fn shown(&self) -> Date {
        self.month.unwrap_or(FIRST_DAY)
    }
}
