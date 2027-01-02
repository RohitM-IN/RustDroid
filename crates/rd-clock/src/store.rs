//! How what Clock knows is kept, and the system's alarms kept in step with it.

use crate::model::{Clock, LAPS, Run};
use crate::settings::Settings;
use crate::world::CITIES;
use crate::{STATE, alarms};
use rd_sdk::Device;
use std::time::{Duration, UNIX_EPOCH};

/// The timer's number with the system.
pub(super) const TIMER_ID: u32 = 1;

impl Clock {
    /// The stopwatch, the timer, the laps, the alarms, the cities and the settings, a line each.
    pub(super) fn state(&self) -> String {
        let ms = |time: Duration| time.as_millis().to_string();
        let run = |run: &Run| {
            let since = run.since.map_or_else(|| "-".into(), ms);
            format!("{} {since}", ms(run.before))
        };
        let laps: Vec<_> = self.laps.iter().map(|&lap| ms(lap)).collect();
        let set_alarms: Vec<_> = self.alarms.iter().map(alarms::write).collect();
        let cities: Vec<_> = self.cities.iter().map(|&c| CITIES[c].0).collect();
        format!(
            "{}\n{} {} {}\n{}\n{} {}\n{}\n{}\n",
            run(&self.stopwatch),
            run(&self.timer),
            ms(self.set),
            ms(self.last),
            laps.join(" "),
            self.planned,
            set_alarms.join(" "),
            cities.join(","),
            self.settings.write()
        )
    }

    /// Takes up what [`Clock::state`] wrote. What cannot be read is left out.
    pub(super) fn restore(&mut self, state: &str) {
        let ms = |word: &str| word.parse().ok().map(Duration::from_millis);
        let mut lines = state.lines();
        let mut line = || lines.next().unwrap_or_default();
        let words = |line: &str| line.split(' ').map(str::to_owned).collect::<Vec<_>>();
        let run = |words: &[String]| Run {
            before: words.first().and_then(|w| ms(w)).unwrap_or_default(),
            since: words.get(1).and_then(|w| ms(w)),
        };
        self.stopwatch = run(&words(line()));
        let timer = words(line());
        self.timer = run(&timer);
        self.set = timer.get(2).and_then(|w| ms(w)).unwrap_or_default();
        self.last = timer.get(3).and_then(|w| ms(w)).unwrap_or_default();
        self.laps = words(line())
            .iter()
            .filter_map(|w| ms(w))
            .take(LAPS)
            .collect();
        let kept = words(line());
        self.planned = kept.first().and_then(|w| w.parse().ok()).unwrap_or(0);
        let kept = kept.iter().filter_map(|w| alarms::read(w));
        self.alarms = kept.take(alarms::MOST).collect();
        let cities = line().split(',');
        let found = cities.filter_map(|name| CITIES.iter().position(|c| c.0 == name));
        self.cities = found.collect();
        self.settings = Settings::read(line());
    }

    /// Keeps what has changed, with the system's alarms in step.
    pub(super) fn keep(&mut self, device: &mut Device) {
        let state = self.state();
        if state == self.kept && self.gone.is_empty() {
            return;
        }
        if let Err(error) = device.storage().write(STATE, state.as_bytes()) {
            println!("[CLOCK] cannot keep: {error}");
        }
        let mut done = match self.rings_at() {
            Some(at) => device.set_alarm(TIMER_ID, UNIX_EPOCH + at),
            None => device.cancel_alarm(TIMER_ID),
        };
        for alarm in &self.alarms {
            done &= match alarms::wakes(alarm) {
                Some(at) => device.set_alarm(alarm.id, UNIX_EPOCH + Duration::from_secs(at)),
                None => device.cancel_alarm(alarm.id),
            };
        }
        self.gone.retain(|&id| !device.cancel_alarm(id));
        // Otherwise tried again at the next look.
        if done {
            self.kept = state;
        }
    }
}
