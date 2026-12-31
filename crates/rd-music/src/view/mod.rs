//! What Music looks like: the list, and the page of the song playing.

use crate::library::Track;
use crate::player::{Message, Music};
use rd_sdk::design::Page;

mod dock;
mod list;
mod playing;

/// Who made a track, or where it is for one that does not say.
fn by(track: &Track) -> &str {
    if track.artist.is_empty() {
        &track.folder
    } else {
        &track.artist
    }
}

/// Minutes and seconds.
fn span(ms: u64) -> String {
    format!("{}:{:02}", ms / 60_000, ms / 1000 % 60)
}

impl Music {
    pub fn screen(&self) -> Page<Message> {
        if self.open {
            self.playing_page()
        } else {
            self.list_page()
        }
    }
}
