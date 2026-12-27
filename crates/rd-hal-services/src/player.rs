//! What is playing, and the thread that feeds the sound device.

use crate::sound::Sound;
use rd_hal::{AudioHal, AudioOut};
use rd_interfaces::audio::Playback;
use std::fs::File;
use std::io;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

/// Frames handed over at a time: little enough that a change is heard soon.
const CHUNK: u64 = 512;
/// Frames over which sound comes in when it starts, and goes out when it is paused: about
/// 20 ms, enough to take the click off and too little to be waited for.
const FADE: u64 = 1024;
const MAX_TITLE: usize = 100;

struct Track {
    title: String,
    sound: Arc<Mutex<Sound>>,
    rate: u32,
    /// As long as the sound is known to be.
    frames: u64,
    /// The next frame to hand over.
    next: u64,
    playing: bool,
}

struct State {
    track: Option<Track>,
    volume: u8,
    /// Counts what makes the device's waiting sound out of date.
    changes: u64,
    /// The `changes` the device has caught up with.
    flushed: u64,
    /// Counts the times a position was chosen, after which what waits is no part of it.
    moves: u64,
    /// Frames handed over and not yet heard, when last looked.
    delay: u64,
}

struct Shared {
    state: Mutex<State>,
    changed: Condvar,
    flushed: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Changes something, so that the thread looks again.
    fn change(&self, change: impl FnOnce(&mut State)) {
        change(&mut self.lock());
        self.changed.notify_all();
    }
}

#[derive(Clone)]
pub struct Player(Arc<Shared>);

/// A new position: what waits in the device is not to be gone back to.
fn moved(state: &mut State) {
    state.delay = 0;
    state.changes += 1;
    state.moves += 1;
}

impl Player {
    pub fn new(hardware: impl AudioHal + 'static) -> Self {
        let shared = Arc::new(Shared {
            state: Mutex::new(State {
                track: None,
                volume: 80,
                changes: 0,
                flushed: 0,
                moves: 0,
                delay: 0,
            }),
            changed: Condvar::new(),
            flushed: Condvar::new(),
        });
        let feeding = Arc::clone(&shared);
        thread::spawn(move || feed(&feeding, &hardware));
        Self(shared)
    }

    pub fn play(&self, title: &str, file: File) -> io::Result<()> {
        let sound = Sound::open(file)?;
        let (rate, frames) = (sound.rate, sound.frames);
        let sound = Arc::new(Mutex::new(sound));
        let title: String = title
            .chars()
            .filter(|c| !c.is_control())
            .take(MAX_TITLE)
            .collect();
        println!("[AUDIO] playing {title}");
        self.0.change(|state| {
            moved(state);
            state.track = Some(Track {
                title,
                sound,
                rate,
                frames,
                next: 0,
                playing: true,
            });
        });
        Ok(())
    }

    /// Waits for the thread to have silenced the device, so that the position is settled.
    fn settle(&self) {
        let state = self.0.lock();
        let changes = state.changes;
        // Not for ever: the device may be stuck.
        let _ = self
            .0
            .flushed
            .wait_timeout_while(state, Duration::from_millis(500), |s| s.flushed < changes);
    }

    pub fn pause(&self, pause: bool) {
        self.0.change(|state| {
            state.changes += 1;
            if let Some(track) = &mut state.track {
                // Played again from the end, it starts over.
                if !pause && track.next >= track.frames {
                    track.next = 0;
                }
                track.playing = !pause;
            }
        });
        self.settle();
    }

    pub fn stop(&self) {
        self.0.change(|state| {
            moved(state);
            state.track = None;
        });
    }

    pub fn seek(&self, ms: u64) {
        self.0.change(|state| {
            moved(state);
            if let Some(track) = &mut state.track {
                let frame = ms.saturating_mul(u64::from(track.rate)) / 1000;
                track.next = frame.min(track.frames);
            }
        });
    }

    pub fn set_volume(&self, volume: u8) {
        // Nothing waiting is thrown away: little does, and the next piece fades to the new level.
        self.0.lock().volume = volume.min(100);
    }

    pub fn status(&self) -> Playback {
        let state = self.0.lock();
        let Some(track) = &state.track else {
            return Playback {
                volume: state.volume,
                ..Playback::default()
            };
        };
        let ms = |frames: u64| frames * 1000 / u64::from(track.rate);
        Playback {
            title: track.title.clone(),
            position_ms: ms(track.next.saturating_sub(state.delay)),
            duration_ms: ms(track.frames),
            playing: track.playing,
            volume: state.volume,
        }
    }
}

fn decoder(sound: &Mutex<Sound>) -> MutexGuard<'_, Sound> {
    sound.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The thread's own side of playing: the device, and what it last did with it.
struct Feeder<'a> {
    shared: &'a Shared,
    hardware: &'a dyn AudioHal,
    output: Option<(u32, Box<dyn AudioOut>)>,
    /// The `changes` it has acted on.
    seen: u64,
    /// The level the last piece ended at; nought when the next is to fade in.
    level: u8,
}

/// Hands the track to the device, a piece at a time, for ever.
fn feed(shared: &Shared, hardware: &dyn AudioHal) -> ! {
    let mut feeder = Feeder {
        shared,
        hardware,
        output: None,
        seen: 0,
        level: 0,
    };
    loop {
        let state = feeder.wait();
        if feeder.seen == state.changes {
            feeder.play_piece(state);
        } else {
            feeder.follow(state);
        }
    }
}

impl<'a> Feeder<'a> {
    /// Sleeps while there is nothing to play and nothing has changed.
    fn wait(&self) -> MutexGuard<'a, State> {
        let mut state = self.shared.lock();
        while self.seen == state.changes && !state.track.as_ref().is_some_and(|t| t.playing) {
            state = self
                .shared
                .changed
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        }
        state
    }

    /// Brings the device up to date with a change, and says that it has.
    fn follow(&mut self, state: MutexGuard<'a, State>) {
        self.seen = state.changes;
        let moves = state.moves;
        // Paused, with sound going: it fades out from where it has got to.
        let pausing = state
            .track
            .as_ref()
            .filter(|t| !t.playing && self.level > 0)
            .map(|t| (Arc::clone(&t.sound), t.next));
        drop(state);
        let from = std::mem::take(&mut self.level);
        match pausing {
            Some((sound, next)) if self.output.is_some() => {
                self.fade_out(&sound, next, from, moves);
            }
            _ => self.silence(moves),
        }
        self.shared.flushed.notify_all();
    }

    fn fade_out(&mut self, sound: &Mutex<Sound>, next: u64, from: u8, moves: u64) {
        let samples = decoder(sound).read(next, FADE, (from, 0));
        let faded = samples.and_then(|samples| {
            if let Some((_, out)) = &mut self.output {
                out.write(&samples)?;
                out.drain()?;
            }
            Ok(samples.len() as u64 / 2)
        });
        let faded = faded.unwrap_or_else(|e| {
            println!("[AUDIO] cannot fade out: {e}");
            0
        });
        self.output = None;
        let mut state = self.shared.lock();
        if state.moves == moves {
            // All that was handed over has been heard: nothing to go back for.
            if let Some(track) = &mut state.track {
                track.next = next + faded;
            }
            state.delay = 0;
        }
        state.flushed = self.seen;
    }

    /// Drops what waits in the device, and goes back to where the sound had got to.
    fn silence(&mut self, moves: u64) {
        let mut unheard = 0;
        if let Some((_, out)) = &mut self.output {
            // Measured now: sound has gone on since it was last looked at.
            unheard = out.delay();
            if let Err(e) = out.stop() {
                println!("[AUDIO] cannot stop: {e}");
                self.output = None;
            }
        }
        let mut state = self.shared.lock();
        if state.moves == moves {
            if let Some(track) = &mut state.track {
                track.next = track.next.saturating_sub(unheard);
            }
            state.delay = 0;
        }
        // A device left open keeps the hardware powered.
        if !state.track.as_ref().is_some_and(|t| t.playing) {
            self.output = None;
        }
        state.flushed = self.seen;
    }

    /// Hands over the next piece of the track.
    fn play_piece(&mut self, state: MutexGuard<'a, State>) {
        let Some(track) = &state.track else {
            return;
        };
        let (sound, from, rate) = (Arc::clone(&track.sound), track.next, track.rate);
        let (volume, moves) = (state.volume, state.moves);
        // Not held while the device takes the sound, which is as long as it plays.
        drop(state);
        let (fade, most) = if self.level == 0 {
            ((0, volume), FADE)
        } else {
            ((self.level, volume), CHUNK)
        };
        self.level = volume;
        let (samples, frames) = {
            let mut sound = decoder(&sound);
            (sound.read(from, most, fade), sound.frames)
        };
        let played = samples.and_then(|samples| self.hand_over(rate, &samples));
        let delay = self.output.as_ref().map_or(0, |(_, out)| out.delay());

        let mut state = self.shared.lock();
        // Another position was asked for meanwhile, and this no longer counts.
        if moves != state.moves {
            return;
        }
        state.delay = delay;
        let changed = self.seen != state.changes;
        let Some(track) = &mut state.track else {
            return;
        };
        track.frames = frames;
        match played {
            // Paused meanwhile: the end is found again on resuming.
            Ok(0) if changed => {}
            Ok(0) => {
                track.playing = false;
                state.delay = 0;
                self.output = None;
                self.level = 0;
                println!("[AUDIO] finished");
            }
            Ok(frames) => track.next = from + frames,
            Err(e) => {
                println!("[AUDIO] cannot play: {e}");
                track.playing = false;
                self.output = None;
            }
        }
    }

    /// Writes to the device, opening it as needed. Returns how many frames went: none at the
    /// end of the track, once all of it has been heard.
    fn hand_over(&mut self, rate: u32, samples: &[i16]) -> io::Result<u64> {
        if samples.is_empty() {
            if let Some((_, out)) = &mut self.output {
                out.drain()?;
            }
            return Ok(0);
        }
        if self.output.as_ref().is_none_or(|(open, _)| *open != rate) {
            // Closed first: the device can be open once.
            self.output = None;
            self.output = Some((rate, self.hardware.open(2, rate)?));
        }
        if let Some((_, out)) = &mut self.output {
            out.write(samples)?;
        }
        Ok(samples.len() as u64 / 2)
    }
}
