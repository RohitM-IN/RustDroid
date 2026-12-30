//! Playing sound files.

use super::kept::Kept;
use crate::Device;
use rd_interfaces::audio::{self, Over, Playback};
use std::fs::File;
use std::os::fd::{AsFd, BorrowedFd};
use std::path::Path;

thread_local! {
    /// Kept: what is playing is asked for several times a second, and a slider sends as it moves.
    static KEPT: Kept = const { Kept::new(audio::NAME) };
}

fn call_with<M: rd_ipc_core::Method>(
    args: &M::Args,
    files: &[BorrowedFd<'_>],
) -> Result<M::Reply, rd_service::Error> {
    KEPT.with(|kept| kept.call::<M>(args, files))
}

fn call<M: rd_ipc_core::Method>(args: &M::Args) -> Result<M::Reply, rd_service::Error> {
    call_with::<M>(args, &[])
}

fn play_over(path: &Path, title: &str, how: Over) -> bool {
    let Ok(file) = File::open(path) else {
        return false;
    };
    call_with::<audio::PlayOver>(&(title.to_owned(), how), &[file.as_fd()]).is_ok()
}

impl Device {
    /// Plays a sound file, in place of whatever was playing. It goes on while another
    /// application is on screen. `false` if it cannot be played.
    pub fn play(&mut self, path: &Path, title: &str) -> bool {
        let Ok(file) = File::open(path) else {
            return false;
        };
        call_with::<audio::Play>(&title.to_owned(), &[file.as_fd()]).is_ok()
    }

    /// Rings a sound file: what is playing waits for it, and then carries on. For what must be
    /// heard, such as an alarm. `false` if it cannot be played.
    pub fn ring(&mut self, path: &Path, title: &str) -> bool {
        play_over(path, title, Over::Pause)
    }

    /// Sounds a short sound file over what is playing, which is lowered meanwhile. `false` if
    /// it cannot be played.
    pub fn chime(&mut self, path: &Path, title: &str) -> bool {
        play_over(path, title, Over::Lower)
    }

    /// How long a sound file lasts, in milliseconds. `None` if it cannot be played.
    pub fn duration(&mut self, path: &Path) -> Option<u64> {
        let file = File::open(path).ok()?;
        call_with::<audio::Probe>(&(), &[file.as_fd()]).ok()
    }

    pub fn pause(&mut self, pause: bool) {
        let _ = call::<audio::Pause>(&pause);
    }

    /// Moves to this many milliseconds from the start.
    pub fn seek(&mut self, ms: u64) {
        let _ = call::<audio::Seek>(&ms);
    }

    /// Percent.
    pub fn set_volume(&mut self, volume: u8) {
        let _ = call::<audio::SetVolume>(&volume);
    }

    /// What is playing. `None` if there is no audio service.
    pub fn playback(&mut self) -> Option<Playback> {
        call::<audio::Status>(&()).ok()
    }
}
