//! What Music does: its state, and what each touch changes.

use crate::library::{self, Folder, Track};
use crate::motion::Tween;
use crate::view;
use rd_sdk::{App, Canvas, Device, Playback, Screen};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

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
    /// How many tracks have had their length asked for.
    probed: usize,
    /// The version of the index the tracks are from, and when it was last asked about.
    version: Option<u64>,
    consulted: Option<Instant>,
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

impl Music {
    /// The folders shown, when it is they that are.
    pub fn folders(&self) -> Option<Vec<Folder>> {
        (self.by_folder && self.inside.is_none()).then(|| library::folders(&self.tracks))
    }

    /// The tracks of the list on screen.
    pub fn listed(&self) -> Vec<usize> {
        let inside = self.inside.as_deref();
        (0..self.tracks.len())
            .filter(|&at| inside.is_none_or(|folder| self.tracks[at].path.parent() == Some(folder)))
            .collect()
    }

    /// How many rows the list has.
    pub fn rows(&self) -> usize {
        self.folders()
            .map_or_else(|| self.listed().len(), |folders| folders.len())
    }

    /// Plays a track of the list on screen.
    fn choose(&mut self, at: usize, device: &mut Device) {
        // From the folders, the whole collection plays on.
        self.queue = self.listed();
        self.play(at, device);
    }

    fn go(&mut self, by_folder: bool, inside: Option<PathBuf>) {
        self.by_folder = by_folder;
        self.inside = inside;
        self.scroll = 0;
        self.speed = 0;
        self.motion.list.run(0.0, 1.0, 500, Instant::now());
    }

    fn play(&mut self, at: usize, device: &mut Device) {
        let Some(track) = self.tracks.get(at) else {
            return;
        };
        self.current = Some(at);
        self.motion.arrived.run(0.0, 1.0, 420, Instant::now());
        self.refused = !device.play(&track.path, &track.title);
        println!("[MUSIC] play {}: {}", at + 1, !self.refused);
        self.look(device);
    }

    /// Where the current track is in the queue.
    fn place(&self) -> Option<usize> {
        let current = self.current?;
        self.queue.iter().position(|&at| at == current)
    }

    /// Any track of the queue but the current one.
    fn any_other(&mut self) -> usize {
        // Xorshift, which is random enough to pick a song.
        self.random ^= self.random << 13;
        self.random ^= self.random >> 7;
        self.random ^= self.random << 17;
        let others = self.queue.len().saturating_sub(1).max(1) as u64;
        let by = 1 + (self.random % others) as usize;
        let from = self.place().unwrap_or(0);
        self.queue
            .get((from + by) % self.queue.len().max(1))
            .copied()
            .unwrap_or(0)
    }

    /// The track `by` places from the current one, going round at the ends.
    pub fn neighbour(&self, by: isize) -> usize {
        let count = self.queue.len().max(1) as isize;
        let at = self.place().map_or(0, |at| at as isize + by);
        self.queue
            .get(at.rem_euclid(count) as usize)
            .copied()
            .unwrap_or(0)
    }

    fn skip(&mut self, by: isize, device: &mut Device) {
        let at = if self.shuffle && by > 0 {
            self.any_other()
        } else {
            self.neighbour(by)
        };
        self.play(at, device);
    }

    /// Takes in what the service says, and sets off what follows from a change.
    fn heard(&mut self, heard: Playback) {
        let now = Instant::now();
        self.looked = Some(now);
        let grown = if heard.playing { 1.0 } else { 0.0 };
        if self.motion.grown.target() != grown {
            self.motion.grown.go(grown, 380, now);
        }
        if self.motion.mini.target() == 0.0 && !heard.title.is_empty() {
            self.motion.mini.go(1.0, 380, now);
        }
        self.heard = heard;
    }

    fn look(&mut self, device: &mut Device) {
        let heard = device.playback().unwrap_or_default();
        self.heard(heard);
    }

    /// Where the song is now: what was heard, moved on by the time since.
    pub fn position(&self) -> u64 {
        let since = match self.looked {
            Some(looked) if self.heard.playing => {
                self.motion.now().saturating_duration_since(looked)
            }
            _ => Duration::ZERO,
        };
        (self.heard.position_ms + since.as_millis() as u64).min(self.heard.duration_ms)
    }

    fn show(&mut self, open: bool) {
        self.open = open;
        let to = if open { 1.0 } else { 0.0 };
        self.motion.sheet.go(to, SHEET, Instant::now());
    }

    /// How much of the full screen is up, 0 to 1.
    pub fn raised(&self) -> f32 {
        let pulled = self.pulled as f32 / rd_sdk::HEIGHT as f32;
        (self.motion.sheet.at(self.motion.now()) - pulled).clamp(0.0, 1.0)
    }

    fn touched(&mut self, area: rd_sdk::Rect) {
        let middle = (area.x + area.width / 2, area.y + area.height / 2);
        self.motion.ripple = Some((middle.0 as i32, middle.1 as i32, Instant::now()));
    }

    /// The current track was playing and has reached its end.
    fn ended(&self, now: &Playback) -> bool {
        self.heard.playing
            && !now.playing
            && now.title == self.heard.title
            && now.duration_ms > 0
            && now.position_ms >= now.duration_ms
    }

    fn toggle(&mut self, device: &mut Device) {
        if self.heard.title.is_empty() {
            self.play(self.current.unwrap_or(0), device);
        } else {
            device.pause(self.heard.playing);
            println!("[MUSIC] paused: {}", self.heard.playing);
            self.look(device);
        }
    }

    /// Whether the small player is showing.
    pub fn has_player(&self) -> bool {
        !self.heard.title.is_empty()
    }

    fn scroll_by(&mut self, pixels: i32) {
        let most = view::most_scroll(self.rows(), self.has_player());
        self.scroll = (self.scroll + pixels).clamp(0, most);
    }

    fn set_volume(&mut self, x: i32, device: &mut Device) {
        let volume = (view::along(view::VOLUME, x) / 10).min(100) as u8;
        let before = self.held.replace(Held::Volume(volume));
        if before != self.held {
            device.set_volume(volume);
            self.heard.volume = volume;
            println!("[MUSIC] volume {volume}");
        }
    }

    fn tap_list(&mut self, x: i32, y: i32, device: &mut Device) {
        if self.has_player() && view::MINI.contains(x, y) {
            if view::MINI_PLAY.contains(x, y) {
                self.touched(view::MINI_PLAY);
                self.toggle(device);
            } else if view::MINI_NEXT.contains(x, y) {
                self.touched(view::MINI_NEXT);
                self.skip(1, device);
            } else {
                self.show(true);
                println!("[MUSIC] opened the player");
            }
        } else if view::TABS.contains(x, y) {
            let by_folder = x >= view::FOLDERS_TAB as i32;
            self.go(by_folder, None);
            println!(
                "[MUSIC] listing {}",
                if by_folder { "folders" } else { "songs" }
            );
        } else if self.inside.is_some() && view::UP.contains(x, y) {
            self.go(true, None);
        } else if view::SHUFFLE_ALL.contains(x, y) && !self.tracks.is_empty() {
            self.shuffle = true;
            self.queue = self.listed();
            let at = self.any_other();
            self.play(at, device);
        } else if let Some(row) = view::row_at(x, y, self.scroll, self.rows()) {
            if let Some(mut folders) = self.folders() {
                let folder = folders.swap_remove(row);
                println!("[MUSIC] folder {}", folder.name);
                self.go(true, Some(folder.path));
            } else if let Some(&at) = self.listed().get(row) {
                if self.current == Some(at) && self.has_player() {
                    self.show(true);
                } else {
                    self.choose(at, device);
                }
            }
        }
    }

    fn tap_player(&mut self, x: i32, y: i32, device: &mut Device) {
        let buttons = [
            view::PLAY,
            view::PREVIOUS,
            view::NEXT,
            view::SHUFFLE,
            view::REPEAT,
        ];
        if let Some(&area) = buttons.iter().find(|area| area.contains(x, y)) {
            self.touched(area);
        }
        if view::CLOSE.contains(x, y) {
            self.show(false);
        } else if view::PLAY.contains(x, y) {
            self.toggle(device);
        } else if view::PREVIOUS.contains(x, y) {
            // Well into a song, it goes back to the start of it, as players do.
            if self.heard.position_ms > 3000 {
                device.seek(0);
                self.look(device);
            } else {
                self.skip(-1, device);
            }
        } else if view::NEXT.contains(x, y) {
            self.skip(1, device);
        } else if view::SHUFFLE.contains(x, y) {
            self.shuffle = !self.shuffle;
        } else if view::REPEAT.contains(x, y) {
            self.repeat = !self.repeat;
        }
    }
}

impl Music {
    /// Takes the tracks from the index, if it has changed. `false` if there is no index.
    fn consult(&mut self, device: &mut Device) -> bool {
        let Some(version) = device.files_version() else {
            return false;
        };
        if self.version == Some(version) {
            return true;
        }
        let Some((version, files)) = device.files() else {
            return false;
        };
        self.version = Some(version);
        let mut tracks = library::indexed(files.into_iter().map(|e| (e.folder, e.path)));
        for track in &mut tracks {
            if let Some(known) = self.tracks.iter().find(|t| t.path == track.path) {
                track.ms = known.ms;
            }
        }
        if tracks != self.tracks {
            // What is chosen is found again by where it is, as positions have moved.
            let path = |at: usize| self.tracks.get(at).map(|t| t.path.clone());
            let current = self.current.and_then(path);
            let queue: Vec<_> = self.queue.iter().filter_map(|&at| path(at)).collect();
            let find = |path: &PathBuf| tracks.iter().position(|t| &t.path == path);
            self.current = current.as_ref().and_then(find);
            self.queue = queue.iter().filter_map(find).collect();
            self.tracks = tracks;
            self.probed = 0;
            println!("[MUSIC] now {} tracks", self.tracks.len());
        }
        true
    }
}

impl App for Music {
    fn start(&mut self, device: &mut Device) {
        if !self.consult(device) {
            self.tracks = library::tracks(&["/sdcard", "/shared"]);
        }
        let opened = Instant::now();
        self.motion.opened = Some(opened);
        self.motion.now = Some(opened);
        self.motion.list.run(0.0, 1.0, 700, opened);
        self.look(device);
        // What was left playing when this was last open.
        self.current = self.tracks.iter().position(|t| t.title == self.heard.title);
        self.queue = self.listed();
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        self.random = now.map_or(1, |since| since.as_nanos() as u64 | 1);
        println!("[MUSIC] {} tracks", self.tracks.len());
    }

    fn draw(&self, screen: &mut Screen) {
        view::draw(self, screen);
    }

    fn tap(&mut self, x: i32, y: i32, device: &mut Device) {
        // A tap stops a moving list rather than choosing from it.
        if std::mem::take(&mut self.speed) != 0 {
            return;
        }
        if self.open {
            self.tap_player(x, y, device);
        } else {
            self.tap_list(x, y, device);
        }
    }

    fn back(&mut self) -> bool {
        if self.open {
            self.show(false);
            true
        } else if self.inside.is_some() {
            self.go(true, None);
            true
        } else {
            false
        }
    }

    fn grab(&mut self, x: i32, y: i32) -> bool {
        self.held = if !self.open || self.heard.duration_ms == 0 {
            None
        } else if view::SEEK_TOUCH.contains(x, y) {
            Some(Held::Seek(view::along(view::SEEK, x)))
        } else if view::VOLUME_TOUCH.contains(x, y) {
            // Where the finger is now is applied as it lands.
            Some(Held::Volume(self.heard.volume))
        } else {
            None
        };
        self.held.is_some()
    }

    fn slide(&mut self, x: i32, _y: i32, device: &mut Device) {
        match &mut self.held {
            Some(Held::Seek(at)) => *at = view::along(view::SEEK, x),
            Some(Held::Volume(_)) => self.set_volume(x, device),
            None => {}
        }
    }

    fn release(&mut self, x: i32, _y: i32, device: &mut Device) {
        match self.held.take() {
            Some(Held::Seek(_)) => {
                let at = u64::from(view::along(view::SEEK, x));
                device.seek(self.heard.duration_ms * at / 1000);
                println!("[MUSIC] seek {at}");
                self.look(device);
            }
            Some(Held::Volume(_)) => {
                self.set_volume(x, device);
                self.held = None;
            }
            None => {}
        }
    }

    fn drag(&mut self, dy: i32) {
        if self.open {
            // The full screen follows the finger down.
            self.pulled = (self.pulled + dy).max(0);
            self.motion.now = Some(Instant::now());
        } else {
            self.speed = -dy;
            self.scroll_by(-dy);
        }
    }

    fn swiped(&mut self, dx: i32, dy: i32) {
        if !self.open {
            return;
        }
        self.speed = 0;
        let pulled = std::mem::take(&mut self.pulled);
        let now = Instant::now();
        self.motion.now = Some(now);
        // From where the finger left it.
        let left = 1.0 - pulled as f32 / rd_sdk::HEIGHT as f32;
        self.motion.sheet.run(left.clamp(0.0, 1.0), 1.0, 240, now);
        if pulled > PULL {
            self.show(false);
        } else if dx.abs() > 140 && dx.abs() > dy.abs() * 2 {
            // Across: to the left for the next song, to the right for the one before.
            self.swipe = Some(if dx < 0 { 1 } else { -1 });
        }
    }

    fn every(&self) -> Option<Duration> {
        if self.speed != 0 || self.motion.busy() || self.probed < self.tracks.len() {
            Some(FRAME)
        } else {
            self.heard.playing.then_some(PLAYING)
        }
    }

    fn update(&mut self, device: &mut Device) {
        let now = Instant::now();
        self.motion.now = Some(now);
        if self.speed != 0 {
            // The list carries on after the finger has gone, slowing.
            self.scroll_by(self.speed);
            self.speed = self.speed * 94 / 100;
        }
        if let Some(by) = self.swipe.take() {
            self.skip(by, device);
        }
        if self
            .consulted
            .is_none_or(|at| now >= at + Duration::from_secs(1))
        {
            self.consulted = Some(now);
            self.consult(device);
        }
        // One at a time, so that the screen is not kept waiting.
        if let Some(track) = self.tracks.get_mut(self.probed) {
            if track.ms == 0 {
                track.ms = device.duration(&track.path).unwrap_or(0);
            }
            self.probed += 1;
        }
        if self.looked.is_some_and(|looked| now < looked + LOOK) {
            return;
        }
        let heard = device.playback().unwrap_or_default();
        let ended = self.ended(&heard);
        self.heard(heard);
        if ended {
            if self.repeat {
                self.play(self.current.unwrap_or(0), device);
            } else if self.tracks.len() > 1 {
                self.skip(1, device);
            }
        }
    }
}
