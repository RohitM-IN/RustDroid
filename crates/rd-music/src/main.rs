//! Music: the songs with a small player under them, and a full screen for the one playing.

mod media;
mod motion;
mod player;
mod view;

use media::{art, library};
use player::Music;

fn main() {
    rd_sdk::run(Music::default())
}
