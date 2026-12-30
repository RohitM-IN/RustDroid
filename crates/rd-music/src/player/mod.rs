//! What Music does: its state, and what each touch changes.

use crate::library::Track;
use crate::motion::Tween;
use crate::view;
use rd_sdk::{Canvas, Picture, Playback};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

mod app;
mod controls;

/// Between pictures while something is on its way somewhere.
const FRAME: Duration = Duration::from_millis(16);

/// Between pictures while only the song goes on, to leave the processor alone.
const PLAYING: Duration = Duration::from_millis(33);

/// How often the service is asked where the song has got to.
const LOOK: Duration = Duration::from_millis(250);

/// How long the full screen takes to come and go.
const SHEET: u32 = 340;

/// A finger that has pulled the full screen this far down puts it away.
const PULL: i32 = 260;

/// The most cover art kept, at a quarter of a megabyte each.
const MOST_COVERS: usize = 32;
/// How long a touched button's ripple lasts.
pub const RIPPLE: f32 = 450.0;

/// The moving parts, all as of `now`.
#[derive(Clone, PartialEq, Default)]
pub struct Motions {
    /// The moment being drawn.
    pub now: Option<Instant>,
    /// When the application was opened, from which endless movement is counted.
    pub opened: Option<Instant>,
    /// The full screen: 0 away, 1 up.
    pub sheet: Tween,
    /// The small player: 0 below the screen, 1 in place.
    pub mini: Tween,
    /// The cover: 0 stepped back, 1 playing.
    pub grown: Tween,
    /// 0 to 1 as a new song's cover arrives.
    pub arrived: Tween,
    /// The list coming in: 0 to 1.
    pub list: Tween,
    /// The button last touched, and when.
    pub ripple: Option<(i32, i32, Instant)>,
}

impl Motions {
    pub fn now(&self) -> Instant {
        self.now.unwrap_or_else(Instant::now)
    }

    /// Seconds since the application was opened.
    pub fn time(&self) -> f32 {
        let opened = self.opened.unwrap_or_else(|| self.now());
        self.now().saturating_duration_since(opened).as_secs_f32()
    }

    /// How far a ripple has spread, 0 to 1.
    pub fn spread(&self) -> Option<(i32, i32, f32)> {
        let (x, y, since) = self.ripple?;
        let passed = self.now().saturating_duration_since(since).as_secs_f32() * 1000.0;
        (passed < RIPPLE).then_some((x, y, passed / RIPPLE))
    }

    fn busy(&self) -> bool {
        let now = self.now();
        [self.sheet, self.mini, self.grown, self.arrived, self.list]
            .iter()
            .any(|t| t.moving(now))
            || self.spread().is_some()
    }
}

/// A slider being held.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Held {
    /// Where along the track, out of 1000.
    Seek(u32),
    /// At this percent.
    Volume(u8),
}

#[derive(Clone, PartialEq, Default)]
pub struct Music {
    pub tracks: Vec<Track>,
    /// The track last asked for.
    pub current: Option<usize>,
    /// The list it was chosen from, which the next and previous go through.
    queue: Vec<usize>,
    /// Folders are listed, rather than all the songs.
    pub by_folder: bool,
    /// The folder that has been opened.
    pub inside: Option<PathBuf>,
    /// How many tracks have had their length asked for, without a media library to say.
    probed: usize,
    /// The cover art asked for, by where the track is: `None` for one that has none.
    covers: HashMap<PathBuf, Option<Rc<Picture>>>,
    /// The version of the media library the tracks are from.
    version: Option<u64>,
    pub heard: Playback,
    /// The last track asked for could not be played.
    pub refused: bool,
    /// The full screen player is wanted.
    pub open: bool,
    pub motion: Motions,
    /// How far a finger has pulled the full screen down.
    pub pulled: i32,
    /// When the service was last asked.
    looked: Option<Instant>,
    /// A swipe across the cover, to be acted on.
    swipe: Option<isize>,
    /// How far the list is scrolled, in pixels, and how fast it is still going.
    pub scroll: i32,
    speed: i32,
    pub shuffle: bool,
    pub repeat: bool,
    pub held: Option<Held>,
    random: u64,
    /// The parts of the full screen that stand still, which are slow to draw.
    pub backdrop: Backdrop,
    /// Both screens as they were when the full one set off, to slide one over the other.
    pub slide: Slide,
}

#[derive(Clone, Default)]
pub struct Slide(pub Rc<RefCell<Option<(Canvas, Canvas)>>>);

impl PartialEq for Slide {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// A picture kept, and what it was drawn for. It says nothing about the state.
#[derive(Clone, Default)]
pub struct Backdrop(pub Rc<RefCell<Option<(view::Look, Canvas)>>>);

impl PartialEq for Backdrop {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}
