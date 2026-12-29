//! The stopwatch, the timer and what each tap does to them.

use super::*;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Time that only passes while running. Moments are counted from 1970, so that they still mean
/// something after being stopped.
#[derive(Clone, PartialEq, Default)]
pub(super) struct Run {
    pub(super) before: Duration,
    pub(super) since: Option<Duration>,
}

impl Run {
    pub(super) fn passed(&self, now: Duration) -> Duration {
        let running = self.since.map(|since| now.saturating_sub(since));
        self.before + running.unwrap_or_default()
    }

    pub(super) fn toggle(&mut self, now: Duration) {
        match self.since.take() {
            Some(since) => self.before += now.saturating_sub(since),
            None => self.since = Some(now),
        }
    }
}

#[derive(Clone, PartialEq, Default)]
pub(super) struct Clock {
    pub(super) tab: usize,
    pub(super) stopwatch: Run,
    pub(super) laps: Vec<Duration>,
    pub(super) timer: Run,
    /// How long the timer was set for.
    pub(super) set: Duration,
    /// Minutes the chosen time zone is ahead of UTC.
    pub(super) zone: i32,
    /// What is on screen: the large figures, and the line under them.
    pub(super) shown: (String, String),
    /// What was last kept.
    pub(super) kept: String,
}

/// Minutes and seconds, with hours once there are any.
pub(super) fn span(time: Duration) -> String {
    let seconds = time.as_secs();
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes:02}:{seconds:02}")
    }
}

pub(super) fn exact(time: Duration) -> String {
    format!("{}.{:02}", span(time), time.subsec_millis() / 10)
}

impl Clock {
    /// The stopwatch, the timer and the laps as three lines of milliseconds.
    pub(super) fn state(&self) -> String {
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
    pub(super) fn restore(&mut self, state: &str) {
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
    pub(super) fn rings_at(&self) -> Option<Duration> {
        let since = self.timer.since?;
        Some(since + self.set.saturating_sub(self.timer.before))
    }

    /// Keeps what has changed, with the alarm in step with the timer.
    pub(super) fn keep(&mut self, device: &mut Device) {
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

    pub(super) fn left(&self, now: Duration) -> Duration {
        self.set.saturating_sub(self.timer.passed(now))
    }

    /// Works out what to show. `true` if the timer has just run out, which brings its tab up.
    pub(super) fn look(&mut self, now: Duration) -> bool {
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
    pub(super) fn refresh(&mut self, device: &mut Device) {
        if self.look(since_1970()) {
            ring(device);
        }
        self.keep(device);
    }

    pub(super) fn press(&mut self, chosen: Message, now: Duration) {
        match chosen {
            Message::Tab(at) => {
                self.tab = at;
                self.shown = Default::default();
                println!("[CLOCK] {}", TABS[at]);
            }
            Message::Left if self.tab == 1 => {
                if self.stopwatch.since.is_some() {
                    self.laps.insert(0, self.stopwatch.passed(now));
                    self.laps.truncate(LAPS);
                } else {
                    self.stopwatch = Run::default();
                    self.laps.clear();
                }
            }
            Message::Left => {
                self.timer = Run::default();
                self.set = Duration::ZERO;
                self.shown = Default::default();
            }
            Message::Right if self.tab == 1 => self.stopwatch.toggle(now),
            Message::Right if !self.set.is_zero() => self.timer.toggle(now),
            Message::Right => {}
            Message::More(at) => {
                self.set += Duration::from_secs(MORE[at].0);
                self.shown.1.clear();
            }
        }
    }
}

pub(super) fn since_1970() -> Duration {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tap(app: &mut Clock, chosen: Message, now: Duration) {
        app.press(chosen, now);
        app.look(now);
    }

    #[test]
    fn the_stopwatch_only_counts_while_running() {
        let (mut app, start) = (Clock::default(), Duration::from_secs(1000));
        let second = Duration::from_secs(1);
        tap(&mut app, Message::Tab(1), start);
        tap(&mut app, Message::Right, start);
        tap(&mut app, Message::Left, start + second);
        tap(&mut app, Message::Right, start + 2 * second);
        app.look(start + 9 * second);
        assert_eq!(app.shown.0, "00:02.00");
        assert_eq!(app.laps, [second]);
    }

    #[test]
    fn the_timer_counts_down_and_says_when_it_is_up() {
        let (mut app, start) = (Clock::default(), Duration::from_secs(1000));
        tap(&mut app, Message::Tab(2), start);
        tap(&mut app, Message::More(0), start);
        tap(&mut app, Message::Right, start);
        app.look(start + Duration::from_millis(9500));
        assert_eq!(app.shown.0, "00:01");
        app.look(start + Duration::from_secs(11));
        assert_eq!(app.shown, ("00:00".into(), "Time is up".into()));
        assert!(app.every().is_none());
    }

    #[test]
    fn a_stopped_application_takes_up_where_it_was() {
        let (mut app, start) = (Clock::default(), Duration::from_secs(1000));
        tap(&mut app, Message::Tab(1), start);
        tap(&mut app, Message::Right, start);
        tap(&mut app, Message::Left, start + Duration::from_secs(1));
        tap(&mut app, Message::Tab(2), start);
        tap(&mut app, Message::More(1), start);
        tap(&mut app, Message::Right, start);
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
    fn hours_are_shown_once_there_are_any() {
        assert_eq!(span(Duration::from_secs(3661)), "1:01:01");
    }
}
