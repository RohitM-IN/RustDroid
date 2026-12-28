//! Clock: the time, a stopwatch and a timer. The stopwatch and timer are kept, so they go on
//! though the system stops this application, and an alarm brings it back when the timer is up.

use rd_sdk::{App, Device, Rect, Screen};
use rd_ui::time::{clock, offset, offset_name};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const TABS: [&str; 3] = ["Clock", "Stopwatch", "Timer"];
const LEFT: Rect = Rect::new(68, 640, 284, 112);
const RIGHT: Rect = Rect::new(368, 640, 284, 112);
/// What the timer can be given more of, in seconds.
const MORE: [(u64, &str); 3] = [(10, "+10 s"), (60, "+1 min"), (600, "+10 min")];
const LAPS: usize = 8;
/// The timer's alarm.
const ALARM: u32 = 1;
/// Where the stopwatch and timer are kept.
const STATE: &str = "state";

fn tab(at: usize) -> Rect {
    Rect::new(36 + at as u32 * 218, 56, 210, 80)
}

fn more(at: usize) -> Rect {
    Rect::new(68 + at as u32 * 200, 800, 184, 96)
}

/// Time that only passes while running. Moments are counted from 1970, so that they still mean
/// something after being stopped.
#[derive(Clone, PartialEq, Default)]
struct Run {
    before: Duration,
    since: Option<Duration>,
}

impl Run {
    fn passed(&self, now: Duration) -> Duration {
        let running = self.since.map(|since| now.saturating_sub(since));
        self.before + running.unwrap_or_default()
    }

    fn toggle(&mut self, now: Duration) {
        match self.since.take() {
            Some(since) => self.before += now.saturating_sub(since),
            None => self.since = Some(now),
        }
    }
}

#[derive(Clone, PartialEq, Default)]
struct Clock {
    tab: usize,
    stopwatch: Run,
    laps: Vec<Duration>,
    timer: Run,
    /// How long the timer was set for.
    set: Duration,
    /// Minutes the chosen time zone is ahead of UTC.
    zone: i32,
    /// What is on screen: the large figures, and the line under them.
    shown: (String, String),
    /// What was last kept.
    kept: String,
}

/// Minutes and seconds, with hours once there are any.
fn span(time: Duration) -> String {
    let seconds = time.as_secs();
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes:02}:{seconds:02}")
    }
}

fn exact(time: Duration) -> String {
    format!("{}.{:02}", span(time), time.subsec_millis() / 10)
}

impl Clock {
    /// The stopwatch, the timer and the laps as three lines of milliseconds.
    fn state(&self) -> String {
        let ms = |time: Duration| time.as_millis().to_string();
        let run = |run: &Run| {
            let since = run.since.map_or_else(|| "-".into(), ms);
            format!("{} {since}", ms(run.before))
        };
        let laps: Vec<_> = self.laps.iter().map(|&lap| ms(lap)).collect();
        format!(
            "{}\n{} {}\n{}\n",
            run(&self.stopwatch),
            run(&self.timer),
            ms(self.set),
            laps.join(" ")
        )
    }

    /// Takes up what [`Clock::state`] wrote. What cannot be read is left at nought.
    fn restore(&mut self, state: &str) {
        let ms = |word: &str| word.parse().ok().map(Duration::from_millis);
        let mut lines = state
            .lines()
            .map(|line| line.split(' ').collect::<Vec<_>>());
        let run = |words: &[&str]| Run {
            before: words.first().and_then(|w| ms(w)).unwrap_or_default(),
            since: words.get(1).and_then(|w| ms(w)),
        };
        self.stopwatch = run(&lines.next().unwrap_or_default());
        let timer = lines.next().unwrap_or_default();
        self.timer = run(&timer);
        self.set = timer.get(2).and_then(|w| ms(w)).unwrap_or_default();
        let laps = lines.next().unwrap_or_default();
        self.laps = laps.iter().filter_map(|w| ms(w)).take(LAPS).collect();
    }

    /// When a running timer will be up.
    fn rings_at(&self) -> Option<Duration> {
        let since = self.timer.since?;
        Some(since + self.set.saturating_sub(self.timer.before))
    }

    /// Keeps what has changed, with the alarm in step with the timer.
    fn keep(&mut self, device: &mut Device) {
        let state = self.state();
        if state == self.kept {
            return;
        }
        if let Err(error) = device.storage().write(STATE, state.as_bytes()) {
            println!("[CLOCK] cannot keep: {error}");
        }
        let set = match self.rings_at() {
            Some(at) => device.set_alarm(ALARM, UNIX_EPOCH + at),
            None => device.cancel_alarm(ALARM),
        };
        // Otherwise tried again at the next look.
        if set {
            self.kept = state;
        }
    }

    fn left(&self, now: Duration) -> Duration {
        self.set.saturating_sub(self.timer.passed(now))
    }

    /// Works out what to show. `true` if the timer has just run out, which brings its tab up.
    fn look(&mut self, now: Duration) -> bool {
        let done = !self.set.is_zero() && self.left(now).is_zero();
        if done {
            self.tab = 2;
            self.timer = Run::default();
            self.set = Duration::ZERO;
            println!("[CLOCK] time is up");
        }
        self.shown = match self.tab {
            0 => clock(
                now.as_secs()
                    .saturating_add_signed(i64::from(self.zone) * 60),
            ),
            1 => (exact(self.stopwatch.passed(now)), String::new()),
            _ => {
                let left = self.left(now);
                // Rounded up, so that nought is only shown at the end.
                let whole = Duration::from_secs(left.as_millis().div_ceil(1000) as u64);
                let line = if done || (self.set.is_zero() && self.shown.1 == "Time is up") {
                    "Time is up"
                } else {
                    ""
                };
                (span(whole), line.into())
            }
        };
        done
    }

    /// Looks, rings if the time is up and keeps what changed.
    fn refresh(&mut self, device: &mut Device) {
        if self.look(since_1970()) {
            ring(device);
        }
        self.keep(device);
    }

    fn press(&mut self, x: i32, y: i32, now: Duration) {
        if let Some(at) = (0..TABS.len()).find(|&at| tab(at).contains(x, y)) {
            self.tab = at;
            self.shown = Default::default();
            println!("[CLOCK] {}", TABS[at]);
            return;
        }
        match self.tab {
            1 if LEFT.contains(x, y) => {
                if self.stopwatch.since.is_some() {
                    self.laps.insert(0, self.stopwatch.passed(now));
                    self.laps.truncate(LAPS);
                } else {
                    self.stopwatch = Run::default();
                    self.laps.clear();
                }
            }
            1 if RIGHT.contains(x, y) => self.stopwatch.toggle(now),
            2 if LEFT.contains(x, y) => {
                self.timer = Run::default();
                self.set = Duration::ZERO;
                self.shown = Default::default();
            }
            2 if RIGHT.contains(x, y) && !self.set.is_zero() => self.timer.toggle(now),
            2 => {
                if let Some(at) = (0..MORE.len()).find(|&at| more(at).contains(x, y)) {
                    self.set += Duration::from_secs(MORE[at].0);
                    self.shown.1.clear();
                }
            }
            _ => {}
        }
    }
}

fn since_1970() -> Duration {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.unwrap_or_default()
}

/// A second of beeping, as a sound file: 8000 samples a second, one byte each.
fn beeps() -> Vec<u8> {
    const RATE: u32 = 8000;
    let mut file = Vec::new();
    file.extend(b"RIFF");
    file.extend((36 + RATE).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16u32.to_le_bytes());
    // Plain samples, one channel.
    file.extend([1, 0, 1, 0]);
    file.extend(RATE.to_le_bytes());
    file.extend(RATE.to_le_bytes());
    file.extend([1, 0, 8, 0]);
    file.extend(b"data");
    file.extend(RATE.to_le_bytes());
    // Four beeps of 1000 Hz, each an eighth of a second, with as long between.
    file.extend((0..RATE).map(|at| match (at / 1000 % 2, at / 4 % 2) {
        (0, 0) => 192,
        (0, _) => 64,
        _ => 128,
    }));
    file
}

fn ring(device: &mut Device) {
    // Seen on the lock screen and in the panel, should the sound be missed.
    device.notify(ALARM, "Timer", "Time is up");
    // Kept in the directory only this application can write to.
    let storage = device.storage();
    if storage.write("ring.wav", &beeps()).is_ok() {
        device.play(std::path::Path::new("/data/ring.wav"), "Timer");
    }
}

impl App for Clock {
    fn start(&mut self, device: &mut Device) {
        self.zone = offset();
        if let Ok(Some(state)) = device.storage().read(STATE) {
            self.restore(&String::from_utf8_lossy(&state));
        }
        // Nothing counts as kept yet, so the alarm is set again should it have been lost.
        self.refresh(device);
    }

    fn draw(&self, screen: &mut Screen) {
        let theme = screen.theme;
        let fonts = screen.fonts;
        for (at, name) in TABS.iter().enumerate() {
            let area = tab(at);
            if at == self.tab {
                screen.button(area, name);
            } else {
                screen.card(area);
                let x = area.x + (area.width - fonts.semibold.width(name, 30.0)) / 2;
                let y = area.y + 22;
                screen
                    .canvas
                    .text(&fonts.semibold, name, x, y, 30.0, theme.text);
            }
        }
        let (figures, line) = &self.shown;
        screen.centred(figures, 300, 140.0);
        screen.centred(line, 500, 36.0);
        match self.tab {
            0 => screen.centred(&offset_name(self.zone), 560, 28.0),
            1 => {
                let running = self.stopwatch.since.is_some();
                screen.button(LEFT, if running { "Lap" } else { "Reset" });
                screen.button(RIGHT, if running { "Stop" } else { "Start" });
                for (at, lap) in self.laps.iter().enumerate() {
                    let y = 800 + at as u32 * 56;
                    screen.centred(&exact(*lap), y, 32.0);
                }
            }
            _ => {
                let running = self.timer.since.is_some();
                screen.button(LEFT, "Reset");
                screen.button(RIGHT, if running { "Pause" } else { "Start" });
                for (at, (_, label)) in MORE.iter().enumerate() {
                    screen.button(more(at), label);
                }
            }
        }
    }

    fn tap(&mut self, x: i32, y: i32, device: &mut Device) {
        self.press(x, y, since_1970());
        self.keep(device);
    }

    fn every(&self) -> Option<Duration> {
        let running = (self.tab == 1 && self.stopwatch.since.is_some())
            || (self.tab == 2 && self.timer.since.is_some());
        running.then_some(Duration::from_millis(50))
    }

    fn update(&mut self, device: &mut Device) {
        // Asked only where it shows: a running stopwatch comes here many times a second.
        if self.tab == 0 {
            self.zone = offset();
        }
        self.refresh(device);
    }
}

fn main() {
    rd_sdk::run(Clock::default())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tap(app: &mut Clock, area: Rect, now: Duration) {
        app.press(area.x as i32 + 1, area.y as i32 + 1, now);
        app.look(now);
    }

    #[test]
    fn the_stopwatch_only_counts_while_running() {
        let (mut app, start) = (Clock::default(), Duration::from_secs(1000));
        let second = Duration::from_secs(1);
        tap(&mut app, tab(1), start);
        tap(&mut app, RIGHT, start);
        tap(&mut app, LEFT, start + second);
        tap(&mut app, RIGHT, start + 2 * second);
        app.look(start + 9 * second);
        assert_eq!(app.shown.0, "00:02.00");
        assert_eq!(app.laps, [second]);
    }

    #[test]
    fn the_timer_counts_down_and_says_when_it_is_up() {
        let (mut app, start) = (Clock::default(), Duration::from_secs(1000));
        tap(&mut app, tab(2), start);
        tap(&mut app, more(0), start);
        tap(&mut app, RIGHT, start);
        app.look(start + Duration::from_millis(9500));
        assert_eq!(app.shown.0, "00:01");
        app.look(start + Duration::from_secs(11));
        assert_eq!(app.shown, ("00:00".into(), "Time is up".into()));
        assert!(app.every().is_none());
    }

    #[test]
    fn a_stopped_application_takes_up_where_it_was() {
        let (mut app, start) = (Clock::default(), Duration::from_secs(1000));
        tap(&mut app, tab(1), start);
        tap(&mut app, RIGHT, start);
        tap(&mut app, LEFT, start + Duration::from_secs(1));
        tap(&mut app, tab(2), start);
        tap(&mut app, more(1), start);
        tap(&mut app, RIGHT, start);
        assert_eq!(app.rings_at(), Some(start + Duration::from_secs(60)));

        let mut again = Clock::default();
        again.restore(&app.state());
        assert_eq!(again.state(), app.state());
        assert!(!again.look(start + Duration::from_secs(59)));
        assert!(again.look(start + Duration::from_secs(3600)));
        assert_eq!(again.shown, ("00:00".into(), "Time is up".into()));
        assert_eq!((again.tab, again.rings_at()), (2, None));
        assert_eq!(
            again.stopwatch.passed(start + 5 * Duration::from_secs(1)),
            Duration::from_secs(5)
        );
        assert_eq!(again.laps, [Duration::from_secs(1)]);
    }

    #[test]
    fn the_ring_is_a_whole_sound_file() {
        let file = beeps();
        assert_eq!(file.len(), 44 + 8000);
        assert_eq!(file[4..8], (file.len() as u32 - 8).to_le_bytes());
    }

    #[test]
    fn hours_are_shown_once_there_are_any() {
        assert_eq!(span(Duration::from_secs(3661)), "1:01:01");
    }
}
