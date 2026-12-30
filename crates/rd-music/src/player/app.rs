//! Music as the system sees it: drawing, fingers and time.

use super::*;
use crate::library::{self};
use crate::view;
use rd_sdk::{App, Device, Screen};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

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
        } else if view::seek_touch_area().contains(x, y) {
            Some(Held::Seek(view::along(view::seek_area(), x)))
        } else if view::volume_touch_area().contains(x, y) {
            // Where the finger is now is applied as it lands.
            Some(Held::Volume(self.heard.volume))
        } else {
            None
        };
        self.held.is_some()
    }

    fn slide(&mut self, x: i32, _y: i32, device: &mut Device) {
        match &mut self.held {
            Some(Held::Seek(at)) => *at = view::along(view::seek_area(), x),
            Some(Held::Volume(_)) => self.set_volume(x, device),
            None => {}
        }
    }

    fn release(&mut self, x: i32, _y: i32, device: &mut Device) {
        match self.held.take() {
            Some(Held::Seek(_)) => {
                let at = u64::from(view::along(view::seek_area(), x));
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
        let left = 1.0 - pulled as f32 / rd_sdk::area().height as f32;
        self.motion.sheet.run(left.clamp(0.0, 1.0), 1.0, 240, now);
        if pulled > rd_sdk::sized(PULL as u32) as i32 {
            self.show(false);
        } else if dx.abs() > rd_sdk::sized(140) as i32 && dx.abs() > dy.abs() * 2 {
            // Across: to the left for the next song, to the right for the one before.
            self.swipe = Some(if dx < 0 { 1 } else { -1 });
        }
    }

    fn every(&self) -> Option<Duration> {
        let probing = self.version.is_none() && self.probed < self.tracks.len();
        let fetching = self.version.is_some() && self.coverless().is_some();
        if self.speed != 0 || self.motion.busy() || probing || fetching {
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
        if self.consult(device) {
            self.fetch_cover(device);
        } else if let Some(track) = self.tracks.get_mut(self.probed) {
            // Without a media library the audio service is asked, one track at a time so that
            // the screen is not kept waiting.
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
