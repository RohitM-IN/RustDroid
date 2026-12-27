//! Playing sound files. One plays at a time: the latest one asked for.

use super::*;

pub const NAME: &str = "rustdroid.audio";

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Playback {
    /// What the player called it. Empty when nothing is loaded.
    pub title: String,
    pub position_ms: u64,
    pub duration_ms: u64,
    /// `false` when paused, or at the end.
    pub playing: bool,
    /// Percent.
    pub volume: u8,
}

methods!("rustdroid.audio" version 1 {
    // Plays the sound file sent with the call, under this title.
    Play = 0 (String) -> ();
    Pause = 1 (bool) -> ();
    Stop = 2 (()) -> ();
    // Moves to this many milliseconds from the start.
    Seek = 3 (u64) -> ();
    SetVolume = 4 (u8) -> ();
    Status = 5 (()) -> Playback;
    // How long the sound file sent with the call lasts, in milliseconds.
    Probe = 6 (()) -> u64;
});
