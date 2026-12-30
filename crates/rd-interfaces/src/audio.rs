//! Playing sound files. One plays at a time, the latest one asked for, unless it is one played
//! over what there is: that pauses or lowers the other, which carries on afterwards.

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

/// What a sound played over another does to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Over {
    /// The other waits, as music does while an alarm rings.
    Pause,
    /// The other goes on more quietly, under a short sound.
    Lower,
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
    // Plays the sound file sent with the call over what is playing, which carries on after it.
    PlayOver = 7 ((String, Over)) -> ();
});
