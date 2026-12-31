//! Music: the songs with a small player under them, and a page for the one playing.

mod media;
mod player;
mod view;

use media::{art, library};
use player::Music;

fn main() {
    rd_sdk::design::run(Music::default())
}
