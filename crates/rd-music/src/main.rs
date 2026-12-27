//! Music: the songs with a small player under them, and a full screen for the one playing.

mod art;
mod library;
mod motion;
mod player;
mod view;

use player::Music;

fn main() {
    rd_sdk::run(Music::default())
}
