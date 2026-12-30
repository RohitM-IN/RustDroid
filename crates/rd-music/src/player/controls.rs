//! What choosing, dragging and time do to what is playing.

use super::*;
use crate::library::{self, Folder, Track};
use crate::view;
use rd_sdk::{Device, MediaKind, Picture, Playback};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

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
    pub(super) fn choose(&mut self, at: usize, device: &mut Device) {
        // From the folders, the whole collection plays on.
        self.queue = self.listed();
        self.play(at, device);
    }

    pub(super) fn go(&mut self, by_folder: bool, inside: Option<PathBuf>) {
        self.by_folder = by_folder;
        self.inside = inside;
        self.scroll = 0;
        self.speed = 0;
        self.motion.list.run(0.0, 1.0, 500, Instant::now());
    }

    pub(super) fn play(&mut self, at: usize, device: &mut Device) {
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
    pub(super) fn place(&self) -> Option<usize> {
        let current = self.current?;
        self.queue.iter().position(|&at| at == current)
    }

    /// Any track of the queue but the current one.
    pub(super) fn any_other(&mut self) -> usize {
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

    pub(super) fn skip(&mut self, by: isize, device: &mut Device) {
        let at = if self.shuffle && by > 0 {
            self.any_other()
        } else {
            self.neighbour(by)
        };
        self.play(at, device);
    }

    /// Takes in what the service says, and sets off what follows from a change.
    pub(super) fn heard(&mut self, heard: Playback) {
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

    pub(super) fn look(&mut self, device: &mut Device) {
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

    pub(super) fn show(&mut self, open: bool) {
        self.open = open;
        let to = if open { 1.0 } else { 0.0 };
        self.motion.sheet.go(to, SHEET, Instant::now());
    }

    /// How much of the full screen is up, 0 to 1.
    pub fn raised(&self) -> f32 {
        let pulled = self.pulled as f32 / rd_sdk::area().height as f32;
        (self.motion.sheet.at(self.motion.now()) - pulled).clamp(0.0, 1.0)
    }

    pub(super) fn touched(&mut self, area: rd_sdk::Rect) {
        let middle = (area.x + area.width / 2, area.y + area.height / 2);
        self.motion.ripple = Some((middle.0 as i32, middle.1 as i32, Instant::now()));
    }

    /// The current track was playing and has reached its end.
    pub(super) fn ended(&self, now: &Playback) -> bool {
        self.heard.playing
            && !now.playing
            && now.title == self.heard.title
            && now.duration_ms > 0
            && now.position_ms >= now.duration_ms
    }

    pub(super) fn toggle(&mut self, device: &mut Device) {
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

    pub(super) fn scroll_by(&mut self, pixels: i32) {
        let most = view::most_scroll(self.rows(), self.has_player());
        self.scroll = (self.scroll + pixels).clamp(0, most);
    }

    pub(super) fn set_volume(&mut self, x: i32, device: &mut Device) {
        let volume = (view::along(view::volume_area(), x) / 10).min(100) as u8;
        let before = self.held.replace(Held::Volume(volume));
        if before != self.held {
            device.set_volume(volume);
            self.heard.volume = volume;
            println!("[MUSIC] volume {volume}");
        }
    }

    pub(super) fn tap_list(&mut self, x: i32, y: i32, device: &mut Device) {
        if self.has_player() && view::mini_area().contains(x, y) {
            if view::mini_play_area().contains(x, y) {
                self.touched(view::mini_play_area());
                self.toggle(device);
            } else if view::mini_next_area().contains(x, y) {
                self.touched(view::mini_next_area());
                self.skip(1, device);
            } else {
                self.show(true);
                println!("[MUSIC] opened the player");
            }
        } else if view::tabs_area().contains(x, y) {
            let by_folder = x >= view::folders_tab() as i32;
            self.go(by_folder, None);
            println!(
                "[MUSIC] listing {}",
                if by_folder { "folders" } else { "songs" }
            );
        } else if self.inside.is_some() && view::up_area().contains(x, y) {
            self.go(true, None);
        } else if view::shuffle_all_area().contains(x, y) && !self.tracks.is_empty() {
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

    pub(super) fn tap_player(&mut self, x: i32, y: i32, device: &mut Device) {
        let buttons = [
            view::play_area(),
            view::previous_area(),
            view::next_area(),
            view::shuffle_area(),
            view::repeat_area(),
        ];
        if let Some(&area) = buttons.iter().find(|area| area.contains(x, y)) {
            self.touched(area);
        }
        if view::close_area().contains(x, y) {
            self.show(false);
        } else if view::play_area().contains(x, y) {
            self.toggle(device);
        } else if view::previous_area().contains(x, y) {
            // Well into a song, it goes back to the start of it, as players do.
            if self.heard.position_ms > 3000 {
                device.seek(0);
                self.look(device);
            } else {
                self.skip(-1, device);
            }
        } else if view::next_area().contains(x, y) {
            self.skip(1, device);
        } else if view::shuffle_area().contains(x, y) {
            self.shuffle = !self.shuffle;
        } else if view::repeat_area().contains(x, y) {
            self.repeat = !self.repeat;
        }
    }
}

impl Music {
    /// Takes the tracks from the media library, if it has changed. `false` if there is none.
    pub(super) fn consult(&mut self, device: &mut Device) -> bool {
        let Some(version) = device.media_version() else {
            return false;
        };
        if self.version == Some(version) {
            return true;
        }
        let Some((version, sounds)) = device.media(MediaKind::Sound) else {
            return false;
        };
        self.version = Some(version);
        let tracks = library::from_library(sounds);
        if tracks != self.tracks {
            // What is chosen is found again by where it is, as positions have moved.
            let path = |at: usize| self.tracks.get(at).map(|t| t.path.clone());
            let current = self.current.and_then(path);
            let queue: Vec<_> = self.queue.iter().filter_map(|&at| path(at)).collect();
            let find = |path: &PathBuf| tracks.iter().position(|t| &t.path == path);
            self.current = current.as_ref().and_then(find);
            self.queue = queue.iter().filter_map(find).collect();
            let count = self.tracks.len();
            self.tracks = tracks;
            // A file that has changed may have other cover art.
            self.covers.clear();
            if count != self.tracks.len() {
                println!("[MUSIC] now {} tracks", self.tracks.len());
            }
        }
        true
    }

    /// The tracks whose cover art is wanted: the one playing, then those in sight.
    fn in_sight(&self) -> Vec<usize> {
        let mut wanted: Vec<usize> = self.current.into_iter().collect();
        if self.folders().is_none() {
            let (first, count) = view::rows_in_sight(self.scroll);
            wanted.extend(self.listed().into_iter().skip(first).take(count));
        }
        wanted
    }

    /// A track in sight whose cover art has not been asked for.
    pub(super) fn coverless(&self) -> Option<&Track> {
        self.in_sight()
            .into_iter()
            .filter_map(|at| self.tracks.get(at))
            .find(|track| !self.covers.contains_key(&track.path))
    }

    /// Asks for one cover, so that the screen is not kept waiting.
    pub(super) fn fetch_cover(&mut self, device: &mut Device) {
        // Without a library there are none to ask for.
        if self.version.is_none() {
            return;
        }
        let Some(track) = self.coverless() else {
            return;
        };
        let (path, title) = (track.path.clone(), track.title.clone());
        let cover = path
            .to_str()
            .and_then(|p| device.thumbnail(p).picture())
            .map(Rc::new);
        if cover.is_some() {
            println!("[MUSIC] cover of {title}");
        }
        if self.covers.len() >= MOST_COVERS {
            let kept: Vec<_> = self
                .in_sight()
                .iter()
                .filter_map(|&at| self.tracks.get(at))
                .map(|t| t.path.clone())
                .collect();
            self.covers.retain(|path, _| kept.contains(path));
        }
        self.covers.insert(path, cover);
    }

    /// The cover art of a track, if it has any and it has been fetched.
    pub fn cover_of(&self, at: usize) -> Option<&Rc<Picture>> {
        self.covers.get(&self.tracks.get(at)?.path)?.as_ref()
    }
}
