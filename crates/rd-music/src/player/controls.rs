//! What choosing and time do to what is playing.

use super::*;
use crate::library::{self, Folder, Track};
use rd_sdk::{Device, MediaKind, Playback, sized};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;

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

    pub(super) fn press(&mut self, message: Message, device: &mut Device) {
        match message {
            Message::ByFolder(by_folder) => {
                (self.by_folder, self.inside) = (by_folder, None);
                let what = if by_folder { "folders" } else { "songs" };
                println!("[MUSIC] listing {what}");
            }
            Message::Folder(path) => {
                println!("[MUSIC] folder {}", path.display());
                (self.by_folder, self.inside) = (true, Some(path));
            }
            Message::Up => self.inside = None,
            Message::Track(at) => {
                if self.current == Some(at) && self.has_player() {
                    self.show(true);
                } else {
                    // From the folders, the whole collection plays on.
                    self.queue = self.listed();
                    self.play(at, device);
                }
            }
            Message::ShuffleAll if !self.tracks.is_empty() => {
                self.shuffle = true;
                self.queue = self.listed();
                let at = self.any_other();
                self.play(at, device);
            }
            Message::ShuffleAll => {}
            Message::Open => self.show(true),
            Message::Close => self.show(false),
            Message::Toggle => self.toggle(device),
            Message::Previous => self.back_one(device),
            Message::Next => self.skip(1, device),
            Message::Shuffle => {
                self.shuffle = !self.shuffle;
                self.hand_on(device);
            }
            Message::Repeat => {
                self.repeat = !self.repeat;
                device.repeat(self.repeat);
            }
            Message::Seek(at) if self.heard.duration_ms > 0 => self.seeking = Some(at),
            Message::Seek(_) => {}
            Message::Seeked => {
                if let Some(at) = self.seeking.take() {
                    device.seek(self.heard.duration_ms * u64::from(at) / 1000);
                    println!("[MUSIC] seek {at}");
                    self.look(device);
                }
            }
            Message::Swipe(dx, dy) => match swiped(dx, dy, sized(PULL), sized(ACROSS)) {
                Some(Message::Previous) => self.skip(-1, device),
                Some(message) => self.press(message, device),
                None => {}
            },
        }
    }

    /// Plays a file another application opened Music on.
    pub(super) fn open_file(&mut self, path: PathBuf, device: &mut Device) {
        let at = match self.tracks.iter().position(|t| t.path == path) {
            Some(at) => at,
            None => {
                let Some(track) = library::track(path) else {
                    return;
                };
                Rc::make_mut(&mut self.tracks).push(track);
                self.tracks.len() - 1
            }
        };
        (self.by_folder, self.inside) = (false, None);
        self.queue = self.listed();
        println!("[MUSIC] asked to open {}", self.tracks[at].title);
        self.play(at, device);
        self.show(true);
    }

    pub(super) fn play(&mut self, at: usize, device: &mut Device) {
        let Some(track) = self.tracks.get(at) else {
            return;
        };
        self.current = Some(at);
        self.seeking = None;
        self.refused = !device.play(&track.path, &track.title);
        self.hand_on(device);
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
        self.draw();
        let others = self.queue.len().saturating_sub(1).max(1) as u64;
        let by = 1 + (self.random % others) as usize;
        let from = self.place().unwrap_or(0);
        self.queue
            .get((from + by) % self.queue.len().max(1))
            .copied()
            .unwrap_or(0)
    }

    /// The track `by` places from the current one, going round at the ends.
    fn neighbour(&self, by: isize) -> usize {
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

    /// Well into a song, it goes back to the start of it, as players do.
    fn back_one(&mut self, device: &mut Device) {
        if self.heard.position_ms > 3000 {
            device.seek(0);
            self.look(device);
        } else {
            self.skip(-1, device);
        }
    }

    /// The next of the numbers that shuffling goes by.
    fn draw(&mut self) -> u64 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 7;
        self.random ^= self.random << 17;
        self.random
    }

    /// Queues with the system what comes before and after the song playing, so that it goes
    /// through them with Music stopped.
    pub(super) fn hand_on(&mut self, device: &mut Device) {
        device.clear_queue();
        device.repeat(self.repeat);
        let Some(current) = self.current else {
            return;
        };
        let (before, after) = self.around(current);
        for (list, later) in [(before, false), (after, true)] {
            for at in list {
                if let Some(track) = self.tracks.get(at) {
                    device.queue(&track.path, &track.title, later);
                }
            }
        }
    }

    /// The songs to go before this one, in playing order, and those to follow it.
    fn around(&mut self, current: usize) -> (Vec<usize>, Vec<usize>) {
        let count = self.queue.len();
        let Some(place) = self.queue.iter().position(|&at| at == current) else {
            return (Vec::new(), Vec::new());
        };
        // Round the list, and no song twice.
        let along = |by: usize| self.queue[(place + by) % count];
        if self.shuffle {
            let mut rest: Vec<usize> = (1..count).map(along).collect();
            let mut after = Vec::new();
            while !rest.is_empty() && after.len() < QUEUED_AFTER {
                let pick = self.draw() as usize % rest.len();
                after.push(rest.swap_remove(pick));
            }
            return (Vec::new(), after);
        }
        let after = (1..count).take(QUEUED_AFTER).map(along).collect();
        let back = QUEUED_BEFORE.min(count - 1);
        let before = (count - back..count).map(along).collect();
        (before, after)
    }

    /// Follows the system, which may have gone on to another song by itself.
    pub(super) fn follow(&mut self, device: &mut Device) {
        let playing = |at: usize| self.tracks.get(at).map(|t| t.title.as_str());
        let title = self.heard.title.as_str();
        if title.is_empty() || self.current.and_then(playing) == Some(title) {
            return;
        }
        if let Some(found) = self.tracks.iter().position(|t| t.title == title) {
            self.current = Some(found);
            self.seeking = None;
            println!("[MUSIC] on to {}", found + 1);
            self.hand_on(device);
        }
    }

    /// Takes in what the service says.
    pub(super) fn heard(&mut self, heard: Playback) {
        self.looked.0 = Some(Instant::now());
        self.heard = heard;
    }

    pub(super) fn look(&mut self, device: &mut Device) {
        let heard = device.playback().unwrap_or_default();
        self.heard(heard);
    }

    fn show(&mut self, open: bool) {
        if open && !self.open {
            println!("[MUSIC] opened the player");
        }
        self.open = open;
        self.seeking = None;
    }

    /// The current track was playing and has reached its end.
    pub(super) fn ended(&self, now: &Playback) -> bool {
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
        if tracks != *self.tracks {
            // What is chosen is found again by where it is, as positions have moved.
            let path = |at: usize| self.tracks.get(at).map(|t| t.path.clone());
            let current = self.current.and_then(path);
            let queue: Vec<_> = self.queue.iter().filter_map(|&at| path(at)).collect();
            // A copy of one opened here, which the library knows nothing of.
            let mut tracks = tracks;
            let own = self.tracks.iter().filter(|t| t.path.starts_with("/data"));
            tracks.extend(own.cloned());
            let find = |path: &PathBuf| tracks.iter().position(|t: &Track| &t.path == path);
            self.current = current.as_ref().and_then(find);
            self.queue = queue.iter().filter_map(find).collect();
            let count = self.tracks.len();
            self.tracks = Rc::new(tracks);
            // A file that has changed may have other cover art.
            self.covers = Default::default();
            if count != self.tracks.len() {
                println!("[MUSIC] now {} tracks", self.tracks.len());
            }
        }
        true
    }

    /// A track on screen whose cover art has not been asked for: the one playing first.
    pub(super) fn coverless(&self) -> Option<PathBuf> {
        let playing = self.current.and_then(|at| self.tracks.get(at));
        let wanted = self.wanted.0.borrow();
        playing
            .map(|track| &track.path)
            .into_iter()
            .chain(wanted.iter())
            .find(|path| !self.covers.contains_key(*path))
            .cloned()
    }

    /// Asks for one cover, so that the screen is not kept waiting.
    pub(super) fn fetch_cover(&mut self, device: &mut Device) {
        // Without a library there are none to ask for.
        if self.version.is_none() {
            return;
        }
        let Some(path) = self.coverless() else {
            return;
        };
        let cover = path
            .to_str()
            .and_then(|p| device.thumbnail(p).picture())
            .map(Rc::new);
        if cover.is_some()
            && let Some(track) = self.tracks.iter().find(|t| t.path == path)
        {
            println!("[MUSIC] cover of {}", track.title);
        }
        let covers = Rc::make_mut(&mut self.covers);
        // Those still on screen are noted again as they are next drawn.
        if covers.len() >= MOST_COVERS {
            covers.clear();
        }
        self.wanted.0.borrow_mut().retain(|of| *of != path);
        covers.insert(path, cover);
    }
}

/// What a finger dragged this far over the cover asks for: down to leave the page, to the left
/// for the next song, to the right for the one before.
fn swiped(dx: i32, dy: i32, down: u32, across: u32) -> Option<Message> {
    if dy > down as i32 && dy > dx.abs() {
        Some(Message::Close)
    } else if dx.unsigned_abs() > across && dx.abs() > dy.abs() * 2 {
        Some(if dx < 0 {
            Message::Next
        } else {
            Message::Previous
        })
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drag_over_the_cover_leaves_or_skips_only_when_it_goes_far_enough() {
        let asked = |dx, dy| swiped(dx, dy, 200, 100);
        assert_eq!(asked(0, 300), Some(Message::Close));
        assert_eq!(asked(-150, 10), Some(Message::Next));
        assert_eq!(asked(150, -10), Some(Message::Previous));
        assert_eq!(asked(0, -300), None);
        assert_eq!(asked(80, 0), None);
        assert_eq!(asked(150, 120), None);
    }
}
