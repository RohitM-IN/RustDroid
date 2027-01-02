//! Music as the system sees it: pages, choices and time.

use super::*;
use crate::library;
use rd_sdk::Device;
use rd_sdk::design::{App, Page};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

impl App for Music {
    type Msg = Message;

    fn page(&self) -> Page<Message> {
        self.screen()
    }

    fn start(&mut self, device: &mut Device) {
        if !self.consult(device) {
            self.tracks = Rc::new(library::tracks(&["/sdcard", "/shared"]));
        }
        self.look(device);
        // What was left playing when this was last open.
        self.current = self.tracks.iter().position(|t| t.title == self.heard.title);
        self.queue = self.listed();
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        self.random = now.map_or(1, |since| since.as_nanos() as u64 | 1);
        println!("[MUSIC] {} tracks", self.tracks.len());
    }

    fn update(&mut self, message: Message, device: &mut Device) {
        self.press(message, device);
    }

    fn every(&self) -> Option<Duration> {
        let probing = self.version.is_none() && self.probed < self.tracks.len();
        let fetching = self.version.is_some() && self.coverless().is_some();
        if probing || fetching {
            Some(FRAME)
        } else {
            self.heard.playing.then_some(LOOK)
        }
    }

    fn tick(&mut self, device: &mut Device) {
        if let Some(path) = device.opened() {
            self.open_file(path, device);
        }
        if self.consult(device) {
            self.fetch_cover(device);
        } else if let Some(track) = Rc::make_mut(&mut self.tracks).get_mut(self.probed) {
            // Without a media library the audio service is asked, one track at a time so that
            // the screen is not kept waiting.
            if track.ms == 0 {
                track.ms = device.duration(&track.path).unwrap_or(0);
            }
            self.probed += 1;
        }
        let now = Instant::now();
        if self.looked.0.is_some_and(|looked| now < looked + LOOK) {
            return;
        }
        let heard = device.playback().unwrap_or_default();
        let ended = self.ended(&heard);
        self.heard(heard);
        self.follow(device);
        if ended {
            if self.repeat {
                self.play(self.current.unwrap_or(0), device);
            } else if self.tracks.len() > 1 {
                self.skip(1, device);
            }
        }
    }
}
