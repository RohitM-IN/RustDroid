//! Clock: the time, a stopwatch and a timer. They go on while another application is on screen,
//! for as long as the system keeps this one.

use rd_sdk::{App, Device, Rect, Screen};
use rd_ui::time::{clock, offset, offset_name};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const TABS: [&str; 3] = ["Clock", "Stopwatch", "Timer"];
const LEFT: Rect = Rect::new(68, 640, 284, 112);
const RIGHT: Rect = Rect::new(368, 640, 284, 112);
/// What the timer can be given more of, in seconds.
const MORE: [(u64, &str); 3] = [(10, "+10 s"), (60, "+1 min"), (600, "+10 min")];
const LAPS: usize = 8;

fn tab(at: usize) -> Rect {
    Rect::new(36 + at as u32 * 218, 56, 210, 80)
}

fn more(at: usize) -> Rect {
    Rect::new(68 + at as u32 * 200, 800, 184, 96)
}

/// Time that only passes while running.
#[derive(Clone, PartialEq, Default)]
struct Run {
    before: Duration,
    since: Option<Instant>,
}

impl Run {
    fn passed(&self, now: Instant) -> Duration {
        self.before + self.since.map_or(Duration::ZERO, |since| now - since)
    }

    fn toggle(&mut self, now: Instant) {
        match self.since.take() {
            Some(since) => self.before += now - since,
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
    fn left(&self, now: Instant) -> Duration {
        self.set.saturating_sub(self.timer.passed(now))
    }

    fn look(&mut self, now: Instant, since_1970: u64) {
        self.shown = match self.tab {
            0 => clock(since_1970.saturating_add_signed(i64::from(self.zone) * 60)),
            1 => (exact(self.stopwatch.passed(now)), String::new()),
            _ => {
                let left = self.left(now);
                let done = !self.set.is_zero() && left.is_zero();
                if done {
                    self.timer = Run::default();
                    self.set = Duration::ZERO;
                    println!("[CLOCK] time is up");
                }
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
    }

    fn press(&mut self, x: i32, y: i32, now: Instant) {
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

fn since_1970() -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.map_or(0, |passed| passed.as_secs())
}

impl App for Clock {
    fn start(&mut self, _device: &mut Device) {
        self.zone = offset();
        self.look(Instant::now(), since_1970());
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

    fn tap(&mut self, x: i32, y: i32, _device: &mut Device) {
        self.press(x, y, Instant::now());
    }

    fn every(&self) -> Option<Duration> {
        let running = (self.tab == 1 && self.stopwatch.since.is_some())
            || (self.tab == 2 && self.timer.since.is_some());
        running.then_some(Duration::from_millis(50))
    }

    fn update(&mut self, _device: &mut Device) {
        // Asked only where it shows: a running stopwatch comes here many times a second.
        if self.tab == 0 {
            self.zone = offset();
        }
        self.look(Instant::now(), since_1970());
    }
}

fn main() {
    rd_sdk::run(Clock::default())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tap(app: &mut Clock, area: Rect, now: Instant) {
        app.press(area.x as i32 + 1, area.y as i32 + 1, now);
        app.look(now, 0);
    }

    #[test]
    fn the_stopwatch_only_counts_while_running() {
        let (mut app, start) = (Clock::default(), Instant::now());
        let second = Duration::from_secs(1);
        tap(&mut app, tab(1), start);
        tap(&mut app, RIGHT, start);
        tap(&mut app, LEFT, start + second);
        tap(&mut app, RIGHT, start + 2 * second);
        app.look(start + 9 * second, 0);
        assert_eq!(app.shown.0, "00:02.00");
        assert_eq!(app.laps, [second]);
    }

    #[test]
    fn the_timer_counts_down_and_says_when_it_is_up() {
        let (mut app, start) = (Clock::default(), Instant::now());
        tap(&mut app, tab(2), start);
        tap(&mut app, more(0), start);
        tap(&mut app, RIGHT, start);
        app.look(start + Duration::from_millis(9500), 0);
        assert_eq!(app.shown.0, "00:01");
        app.look(start + Duration::from_secs(11), 0);
        assert_eq!(app.shown, ("00:00".into(), "Time is up".into()));
        assert!(app.every().is_none());
    }

    #[test]
    fn hours_are_shown_once_there_are_any() {
        assert_eq!(span(Duration::from_secs(3661)), "1:01:01");
    }
}
