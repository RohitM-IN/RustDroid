//! What is playing, and the thread that feeds the sound device.

use crate::sound::Sound;
use rd_hal::{AudioHal, AudioOut};
use rd_interfaces::audio::{Over, Playback};
use std::collections::VecDeque;
use std::fs::File;
use std::io::{self, Seek};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

/// Frames handed over at a time: little enough that a change is heard soon.
const CHUNK: u64 = 512;
/// Frames over which sound comes in when it starts, and goes out when it is paused: about
/// 20 ms, enough to take the click off and too little to be waited for.
const FADE: u64 = 1024;
const MAX_TITLE: usize = 100;
/// How much of its level, in two fifths, a sound keeps while another is played over it.
const LOWERED: u16 = 2;
/// The most sounds queued to go before what is playing, and after it. Each is a file held
/// open.
const BEFORE: usize = 8;
const AFTER: usize = 24;
/// Going back this far in, in seconds, starts the sound again instead.
const BEGUN: u64 = 3;

struct Track {
    title: String,
    sound: Arc<Mutex<Sound>>,
    rate: u32,
    /// As long as the sound is known to be.
    frames: u64,
    /// The next frame to hand over.
    next: u64,
    playing: bool,
    /// Played over another, which comes back when this is done.
    over: bool,
    /// Its file, to queue it again.
    file: File,
}

/// A sound waiting in the queue.
struct Queued {
    title: String,
    file: File,
}

/// A short sound mixed into the track, which is lowered for as long as it lasts.
#[derive(Clone)]
struct Mixed {
    sound: Arc<Mutex<Sound>>,
    rate: u32,
    /// Frames of the track it has been mixed into.
    done: u64,
}

struct State {
    track: Option<Track>,
    /// What waits for the track to be done, when that was played over it.
    held: Option<Track>,
    mixed: Option<Mixed>,
    volume: u8,
    /// Counts what makes the device's waiting sound out of date.
    changes: u64,
    /// The `changes` the device has caught up with.
    flushed: u64,
    /// Counts the times a position was chosen, after which what waits is no part of it.
    moves: u64,
    /// Frames handed over and not yet heard, when last looked.
    delay: u64,
    /// What goes before the track, the nearest last, and after it, the nearest first.
    before: Vec<Queued>,
    after: VecDeque<Queued>,
    /// Whether the track starts again when it ends.
    repeat: bool,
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

/// Whether the track is one played over another.
fn over(state: &State) -> bool {
    state.track.as_ref().is_some_and(|t| t.over)
}

/// The track that was played over is done with: what waited for it takes its place.
fn give_back(state: &mut State) {
    state.track = state.held.take();
    state.mixed = None;
    state.delay = 0;
}

fn load(title: &str, mut file: File) -> io::Result<Track> {
    // One queued again has been read before.
    file.rewind()?;
    let kept = file.try_clone()?;
    let sound = Sound::open(file)?;
    let (rate, frames) = (sound.rate, sound.frames);
    let title: String = title
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_TITLE)
        .collect();
    Ok(Track {
        title,
        sound: Arc::new(Mutex::new(sound)),
        rate,
        frames,
        next: 0,
        playing: true,
        over: false,
        file: kept,
    })
}

/// Moves along the queue: what is playing joins the other side of it, and the nearest on
/// this one takes its place. One that cannot be read is passed over. `false` at the end.
fn step(state: &mut State, forward: bool) -> bool {
    loop {
        let next = if forward {
            state.after.pop_front()
        } else {
            state.before.pop()
        };
        let Some(next) = next else {
            return false;
        };
        let track = match load(&next.title, next.file) {
            Ok(track) => track,
            Err(e) => {
                println!("[AUDIO] cannot play {}: {e}", next.title);
                continue;
            }
        };
        println!("[AUDIO] playing {} from the queue", track.title);
        if let Some(left) = state.track.replace(track) {
            let left = Queued {
                title: left.title,
                file: left.file,
            };
            if forward {
                state.before.push(left);
                if state.before.len() > BEFORE {
                    state.before.remove(0);
                }
            } else {
                state.after.push_front(left);
                state.after.truncate(AFTER);
            }
        }
        state.mixed = None;
        moved(state);
        return true;
    }
}

impl Player {
    pub fn new(hardware: impl AudioHal + 'static) -> Self {
        let shared = Arc::new(Shared {
            state: Mutex::new(State {
                track: None,
                held: None,
                mixed: None,
                volume: 80,
                changes: 0,
                flushed: 0,
                moves: 0,
                delay: 0,
                before: Vec::new(),
                after: VecDeque::new(),
                repeat: false,
            }),
            changed: Condvar::new(),
            flushed: Condvar::new(),
        });
        let feeding = Arc::clone(&shared);
        thread::spawn(move || feed(&feeding, &hardware));
        Self(shared)
    }

    /// Plays a sound in place of everything there is.
    pub fn play(&self, title: &str, file: File) -> io::Result<()> {
        let track = load(title, file)?;
        println!("[AUDIO] playing {}", track.title);
        self.0.change(|state| {
            moved(state);
            state.held = None;
            state.mixed = None;
            state.track = Some(track);
            state.before.clear();
            state.after.clear();
            state.repeat = false;
        });
        Ok(())
    }

    /// Plays a sound over what is playing, which carries on afterwards. With nothing playing
    /// there is nothing to lower, and the sound plays alone.
    pub fn play_over(&self, title: &str, file: File, how: Over) -> io::Result<()> {
        let mut track = load(title, file)?;
        println!("[AUDIO] playing {} over, {how:?}", track.title);
        self.0.change(|state| {
            let playing = state.track.as_ref().is_some_and(|t| t.playing);
            if how == Over::Lower && playing {
                // A chime is not heard over an alarm.
                if !over(state) {
                    state.mixed = Some(Mixed {
                        sound: track.sound,
                        rate: track.rate,
                        done: 0,
                    });
                }
                return;
            }
            // One alarm takes the place of another, and what waited goes on waiting.
            if !over(state) {
                let unheard = state.delay;
                state.held = state.track.take().map(|mut held| {
                    held.next = held.next.saturating_sub(unheard);
                    held
                });
            }
            moved(state);
            state.mixed = None;
            track.over = true;
            state.track = Some(track);
        });
        Ok(())
    }

    /// See the `audio` interface.
    pub fn queue(&self, title: &str, file: File, after: bool) {
        let queued = Queued {
            title: title.to_owned(),
            file,
        };
        self.0.change(|state| {
            if !after {
                state.before.push(queued);
                if state.before.len() > BEFORE {
                    state.before.remove(0);
                }
            } else if state.after.len() < AFTER {
                state.after.push_back(queued);
            }
        });
    }

    pub fn clear_queue(&self) {
        self.0.change(|state| {
            state.before.clear();
            state.after.clear();
        });
    }

    pub fn repeat(&self, repeat: bool) {
        self.0.change(|state| state.repeat = repeat);
    }

    pub fn skip(&self, forward: bool) {
        self.0.change(|state| {
            // What is played over another, as an alarm, is not part of the queue.
            if over(state) {
                return;
            }
            let Some(track) = &state.track else {
                return;
            };
            let begun = track.next > BEGUN * u64::from(track.rate);
            if !forward && (begun || state.before.is_empty()) {
                moved(state);
                if let Some(track) = &mut state.track {
                    (track.next, track.playing) = (0, true);
                }
            } else {
                step(state, forward);
            }
        });
        self.settle();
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
            // Pausing what was played over another dismisses it, and the other stays paused.
            if pause && over(state) {
                moved(state);
                give_back(state);
            } else {
                state.changes += 1;
            }
            if pause {
                state.mixed = None;
            }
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

    /// Ends what is playing. What it was played over, if anything, carries on.
    pub fn stop(&self) {
        self.0.change(|state| {
            moved(state);
            if over(state) {
                give_back(state);
            } else {
                state.track = None;
                state.mixed = None;
            }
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
                previous: !state.before.is_empty(),
                next: !state.after.is_empty(),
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
            previous: !state.before.is_empty(),
            next: !state.after.is_empty(),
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
    /// The `moves` of what it last handed over.
    moves: u64,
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
        moves: 0,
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
        // Whether what is in the device is part of what is now the track, where it now is.
        let sounding = moves == self.moves;
        // Paused, with sound going: it fades out from where it has got to.
        let pausing = state
            .track
            .as_ref()
            .filter(|t| sounding && !t.playing && self.level > 0)
            .map(|t| (Arc::clone(&t.sound), t.next));
        drop(state);
        let from = std::mem::take(&mut self.level);
        match pausing {
            Some((sound, next)) if self.output.is_some() => {
                self.fade_out(&sound, next, from, moves);
            }
            _ => self.silence(moves, sounding),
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
    fn silence(&mut self, moves: u64, sounding: bool) {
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
            if let Some(track) = &mut state.track
                && sounding
            {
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
        let mixed = state.mixed.clone();
        // Not held while the device takes the sound, which is as long as it plays.
        drop(state);
        self.moves = moves;
        let full = volume;
        let volume = match mixed {
            Some(_) => (u16::from(volume) * LOWERED / 5) as u8,
            None => volume,
        };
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
        // Whether the sound mixed in has more to come, and the frames it was mixed into.
        let mut more = false;
        let mut frames_mixed = 0;
        let played = samples.and_then(|mut samples| {
            if let Some(mixed) = &mixed {
                frames_mixed = samples.len() as u64 / 2;
                more = mix(&mut samples, rate, mixed, full).unwrap_or_else(|e| {
                    println!("[AUDIO] cannot mix: {e}");
                    false
                });
            }
            self.hand_over(rate, &samples)
        });
        let delay = self.output.as_ref().map_or(0, |(_, out)| out.delay());

        let mut state = self.shared.lock();
        // Another position was asked for meanwhile, and this no longer counts.
        if moves != state.moves {
            return;
        }
        state.delay = delay;
        // Unless another has taken its place meanwhile.
        if let Some(mixed) = &mixed
            && let Some(now) = &mut state.mixed
            && Arc::ptr_eq(&now.sound, &mixed.sound)
        {
            now.done += frames_mixed;
            if !more {
                state.mixed = None;
            }
        }
        let changed = self.seen != state.changes;
        // At the end of one not played over another, it starts again or the next follows.
        if matches!(played, Ok(0)) && !changed && !over(&state) && state.track.is_some() {
            if state.repeat {
                if let Some(track) = &mut state.track {
                    track.next = 0;
                }
                state.delay = 0;
                return;
            }
            if step(&mut state, true) {
                self.level = 0;
                return;
            }
        }
        let Some(track) = &mut state.track else {
            return;
        };
        track.frames = frames;
        match played {
            // Paused meanwhile: the end is found again on resuming.
            Ok(0) if changed => {}
            Ok(0) => {
                track.playing = false;
                if track.over {
                    give_back(&mut state);
                }
                state.delay = 0;
                state.mixed = None;
                self.output = None;
                self.level = 0;
                println!("[AUDIO] finished");
            }
            Ok(frames) => track.next = from + frames,
            Err(e) => {
                println!("[AUDIO] cannot play: {e}");
                track.playing = false;
                if track.over {
                    give_back(&mut state);
                }
                self.output = None;
                self.level = 0;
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

/// Adds the next of `mixed` to a piece of the track, which is at `rate`. `false` once there is
/// no more of it.
fn mix(into: &mut [i16], rate: u32, mixed: &Mixed, volume: u8) -> io::Result<bool> {
    let frames = into.len() as u64 / 2;
    if frames == 0 {
        return Ok(true);
    }
    // The frame of the sound heard with a frame of the track: the nearest before it will do.
    let at = |frame: u64| (mixed.done + frame) * u64::from(mixed.rate) / u64::from(rate);
    let first = at(0);
    let wanted = at(frames - 1) - first + 1;
    let added = decoder(&mixed.sound).read(first, wanted, (volume, volume))?;
    for (frame, out) in (0..).zip(into.as_chunks_mut::<2>().0.iter_mut()) {
        let from = (at(frame) - first) as usize * 2;
        if let Some(added) = added.get(from..from + 2) {
            out[0] = out[0].saturating_add(added[0]);
            out[1] = out[1].saturating_add(added[1]);
        }
    }
    Ok(added.len() as u64 / 2 == wanted)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::Instant;

    /// What has been written to the device.
    type Heard = Arc<Mutex<Vec<i16>>>;

    struct Speaker(Heard);

    impl AudioOut for Speaker {
        fn write(&mut self, samples: &[i16]) -> io::Result<()> {
            self.0.lock().unwrap().extend_from_slice(samples);
            // Several times as fast as it would be heard, at 8000 frames a second.
            thread::sleep(Duration::from_micros(samples.len() as u64 * 16));
            Ok(())
        }

        fn delay(&self) -> u64 {
            0
        }

        fn drain(&mut self) -> io::Result<()> {
            Ok(())
        }

        fn stop(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl AudioHal for Speaker {
        fn open(&self, _channels: u32, _rate: u32) -> io::Result<Box<dyn AudioOut>> {
            Ok(Box::new(Speaker(Arc::clone(&self.0))))
        }
    }

    /// A sound file of one level throughout.
    fn level(name: &str, frames: u32, level: i16) -> File {
        let data = frames * 2;
        let mut bytes = b"RIFF".to_vec();
        bytes.extend((36 + data).to_le_bytes());
        bytes.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
        bytes.extend(8000_u32.to_le_bytes());
        bytes.extend(16_000_u32.to_le_bytes());
        bytes.extend(b"\x02\0\x10\0data");
        bytes.extend(data.to_le_bytes());
        bytes.extend((0..frames).flat_map(|_| level.to_le_bytes()));
        let path = std::env::temp_dir().join(format!("rd-player-{}-{name}", std::process::id()));
        fs::write(&path, bytes).unwrap();
        let file = File::open(&path).unwrap();
        fs::remove_file(path).unwrap();
        file
    }

    fn until(player: &Player, what: impl Fn(&Playback) -> bool) -> Playback {
        let started = Instant::now();
        loop {
            let status = player.status();
            if what(&status) {
                return status;
            }
            assert!(started.elapsed() < Duration::from_secs(10), "{status:?}");
            thread::sleep(Duration::from_millis(2));
        }
    }

    /// A player some way into a long piece of music.
    fn playing(name: &str) -> (Player, Heard) {
        let heard = Heard::default();
        let player = Player::new(Speaker(Arc::clone(&heard)));
        let music = level(name, 80_000, 10_000);
        player.play("music", music).unwrap();
        until(&player, |s| s.position_ms > 200);
        (player, heard)
    }

    #[test]
    fn music_waits_for_an_alarm_and_then_carries_on() {
        let (player, _) = playing("alarm");
        let before = player.status().position_ms;
        let bell = level("alarm-bell", 4000, 1000);
        player.play_over("bell", bell, Over::Pause).unwrap();
        assert_eq!(player.status().title, "bell");
        let after = until(&player, |s| s.title == "music");
        assert!(after.playing && after.position_ms >= before, "{after:?}");
        until(&player, |s| s.position_ms > after.position_ms);
    }

    #[test]
    fn music_is_lowered_under_a_chime() {
        let (player, heard) = playing("chime");
        let chime = level("chime-chime", 2000, 1000);
        player.play_over("chime", chime, Over::Lower).unwrap();
        assert_eq!(player.status().title, "music");
        // At the volume of 80, the music alone, and the two together with the music lowered.
        let (alone, both) = (6400, 1024 + 640);
        let started = Instant::now();
        loop {
            let heard = heard.lock().unwrap().clone();
            let mixed = heard.iter().rposition(|&s| s == both);
            if mixed.is_some_and(|at| heard[at..].contains(&alone)) {
                break;
            }
            assert!(started.elapsed() < Duration::from_secs(10));
            thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn pausing_an_alarm_leaves_the_music_paused_and_stopping_it_does_not() {
        let (player, _) = playing("dismiss");
        let long = |name| level(name, 80_000, 1000);
        player
            .play_over("bell", long("dismiss-one"), Over::Pause)
            .unwrap();
        player.pause(true);
        let status = player.status();
        assert_eq!((status.title.as_str(), status.playing), ("music", false));
        player.pause(false);
        player
            .play_over("bell", long("dismiss-two"), Over::Pause)
            .unwrap();
        player.stop();
        let status = player.status();
        assert_eq!((status.title.as_str(), status.playing), ("music", true));
    }

    #[test]
    fn what_is_queued_follows_and_can_be_gone_back_to() {
        let (player, _) = playing("queue");
        let short = |name: &str| level(&format!("queue-{name}"), 4000, 1000);
        player.queue("second", short("second"), true);
        player.queue("third", level("queue-third", 80_000, 1000), true);
        let status = player.status();
        assert_eq!((status.previous, status.next), (false, true));
        player.skip(true);
        assert_eq!(player.status().title, "second");
        // It ends by itself, and the next follows.
        let third = until(&player, |s| s.title == "third");
        assert!(third.playing && third.previous && !third.next);
        player.skip(false);
        assert_eq!(player.status().title, "second");
        // There is none before the first to go back to, so it starts again.
        player.skip(false);
        assert_eq!(player.status().title, "music");
        player.skip(false);
        assert_eq!(player.status().title, "music");
        assert!(player.status().playing);
    }
}
