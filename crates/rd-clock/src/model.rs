//! Everything Clock knows, what each tap does to it, and how it is kept.

use crate::alarms::{self, Alarm, twelve};
use crate::draft::{Draft, next_minute};
use crate::settings::{Change, Choice, DURATIONS, Settings};
use crate::store::TIMER_ID;
use crate::wheels::Wheel;
use crate::{ALARM, Message, TABS, TIMER, WORLD, ring};
use rd_sdk::Device;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub(super) const LAPS: usize = 8;
/// The ready-made timers, in seconds.
pub(super) const PRESETS: [u64; 4] = [10, 180, 900, 1800];

/// What lies over the alarms.
#[derive(Clone, PartialEq, Default)]
pub(super) enum Over {
    #[default]
    Nothing,
    Menu,
    /// The settings, with the row that is open.
    Settings(Option<Choice>),
    /// The alarms chosen for deleting, by their numbers with the system.
    Select(Vec<u32>),
}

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

#[derive(Clone, PartialEq)]
pub(super) struct Clock {
    pub(super) tab: usize,
    pub(super) stopwatch: Run,
    pub(super) laps: Vec<Duration>,
    pub(super) timer: Run,
    /// How long the timer was set for; nought while there is none.
    pub(super) set: Duration,
    /// How long it was last set for, which "Restart" sets it for again.
    pub(super) last: Duration,
    /// The timer's hours, minutes and seconds, as next to be started.
    pub(super) wheels: [Wheel; 3],
    pub(super) alarms: Vec<Alarm>,
    pub(super) settings: Settings,
    pub(super) over: Over,
    pub(super) draft: Option<Draft>,
    /// The cities shown, by their place in [`CITIES`].
    pub(super) cities: Vec<usize>,
    pub(super) choosing_city: bool,
    pub(super) query: String,
    /// The alarm or timer that is ringing, by its number with the system.
    pub(super) ringing: Option<u32>,
    /// The system has been told to show this over the lock screen.
    pub(super) raised: bool,
    /// A passing word, and until when it shows.
    pub(super) toast: Option<(String, Duration)>,
    /// Minutes the chosen time zone is ahead of UTC.
    pub(super) zone: i32,
    /// The zone the alarms were planned in.
    pub(super) planned: i32,
    /// The time the screen shows.
    pub(super) now: Duration,
    /// Alarms of the system to be cancelled.
    pub(super) gone: Vec<u32>,
    /// What was last kept.
    pub(super) kept: String,
}

impl Default for Clock {
    fn default() -> Self {
        Self {
            tab: WORLD,
            stopwatch: Run::default(),
            laps: Vec::new(),
            timer: Run::default(),
            set: Duration::ZERO,
            last: Duration::ZERO,
            wheels: [Wheel::new(0, 100), Wheel::new(5, 60), Wheel::new(0, 60)],
            alarms: Vec::new(),
            settings: Settings::default(),
            over: Over::Nothing,
            draft: None,
            cities: Vec::new(),
            choosing_city: false,
            query: String::new(),
            ringing: None,
            raised: false,
            toast: None,
            zone: 0,
            planned: 0,
            now: Duration::ZERO,
            gone: Vec::new(),
            kept: String::new(),
        }
    }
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
    /// When a running timer will be up.
    pub(super) fn rings_at(&self) -> Option<Duration> {
        let since = self.timer.since?;
        Some(since + self.set.saturating_sub(self.timer.before))
    }

    pub(super) fn left(&self, now: Duration) -> Duration {
        self.set.saturating_sub(self.timer.passed(now))
    }

    /// Takes in that it is `now`. What has become due is given, and its tab brought up.
    pub(super) fn look(&mut self, now: Duration) -> Vec<(u32, String, String, ring::Sound)> {
        self.now = now;
        self.toast = self.toast.take().filter(|(_, until)| now < *until);
        let local = self.local(now);
        if let Some(draft) = &mut self.draft {
            draft.follow(local);
        }
        let mut due = Vec::new();
        if !self.set.is_zero() && self.left(now).is_zero() {
            self.tab = TIMER;
            self.timer = Run::default();
            self.set = Duration::ZERO;
            println!("[CLOCK] time is up");
            // An alarm already ringing keeps the screen: it has more to answer.
            self.ringing.get_or_insert(TIMER_ID);
            let sound = self.sound(self.settings.timer_tone, self.settings.timer_gradual);
            due.push((TIMER_ID, "Timer".into(), "Time is up".into(), sound));
        }
        let seconds = now.as_secs();
        let moved = self.planned != self.zone;
        self.planned = self.zone;
        let (tone, gradual) = (self.settings.tone, self.settings.gradual);
        let usual = self.sound(tone, gradual);
        for alarm in &mut self.alarms {
            // The time of day stays, so a new zone changes when that is.
            if moved && alarm.next > seconds {
                alarm.next = alarms::next(alarm, seconds, self.zone);
            }
            if alarms::due(alarm, seconds, self.zone) {
                let (hour, half) = twelve(alarm.hour);
                let time = format!("{hour}:{:02} {half}", alarm.minute);
                println!("[CLOCK] alarm {time}");
                self.tab = ALARM;
                self.ringing = Some(alarm.id);
                let name = if alarm.label.is_empty() {
                    "Alarm"
                } else {
                    alarm.label.as_str()
                };
                let sound = ring::Sound {
                    tone: alarm.tone,
                    ..usual
                };
                due.push((alarm.id, name.into(), time, sound));
            }
        }
        due
    }

    fn sound(&self, tone: usize, gradual: bool) -> ring::Sound {
        ring::Sound {
            tone,
            seconds: DURATIONS[self.settings.duration].1,
            volume: self.settings.volume,
            gradual,
        }
    }

    /// Looks, rings what is due and keeps what changed.
    pub(super) fn refresh(&mut self, device: &mut Device) {
        let due = self.look(since_1970());
        // Asked anew for each ring: leaving one unanswered ends its time over the lock screen.
        if !due.is_empty() {
            self.raised = false;
        }
        for (id, title, text, sound) in due {
            ring::ring(device, id, &title, &text, sound);
        }
        self.keep(device);
        // Over the lock screen for as long as an alarm rings. Refused until on screen, and
        // then asked again.
        let ringing = self.ringing.is_some();
        if ringing != self.raised && device.show_over_lock(ringing) {
            self.raised = ringing;
        }
    }

    fn start_timer(&mut self, length: Duration, now: Duration) {
        if !length.is_zero() {
            (self.set, self.last) = (length, length);
            self.timer = Run::default();
            self.timer.toggle(now);
            println!("[CLOCK] timer {}", span(length));
        }
    }

    /// A button of the timer's notification: it starts the same timer again.
    pub(super) fn pressed(&mut self, id: u32, now: Duration) {
        if id == TIMER_ID && !self.last.is_zero() {
            println!("[CLOCK] timer restarted");
            self.tab = TIMER;
            self.ringing = self.ringing.filter(|&ringing| ringing != id);
            self.start_timer(self.last, now);
        }
    }

    /// `now` as the clock on the wall has it, in seconds since 1970.
    fn local(&self, now: Duration) -> u64 {
        now.as_secs()
            .saturating_add_signed(i64::from(self.zone) * 60)
    }

    /// Says how long it is until an alarm due `at`, so that one for tomorrow is not taken for
    /// one for today.
    fn say(&mut self, at: u64, now: Duration) {
        let span = alarms::span_until(at, now.as_secs());
        let text = format!("Alarm set for {span} from now");
        self.toast = Some((text, now + Duration::from_secs(4)));
    }

    /// Opens the editor on the alarm at `at`, or on a new one a minute from now.
    fn edit(&mut self, at: Option<usize>, now: Duration) {
        let local = self.local(now);
        let found = at.and_then(|at| self.alarms.get(at)).cloned();
        let new = || {
            let (hour, minute) = next_minute(local);
            Alarm {
                hour,
                minute,
                tone: self.settings.tone,
                ..Alarm::default()
            }
        };
        let alarm = found.unwrap_or_else(new);
        self.draft = Some(Draft::of(at, alarm, local / 86_400));
    }

    fn save_alarm(&mut self, now: Duration) {
        let local = self.local(now);
        let Some(mut draft) = self.draft.take() else {
            return;
        };
        let old = draft.at.and_then(|at| self.alarms.get(at)).map(|a| a.id);
        let Some(id) = old.or_else(|| alarms::free_id(&self.alarms)) else {
            return;
        };
        // The minute offered may have begun since it was last shown.
        draft.follow(local);
        let mut alarm = draft.alarm(now.as_secs(), self.zone);
        alarm.id = id;
        let next = alarm.next;
        match draft.at.filter(|_| old.is_some()) {
            Some(at) => self.alarms[at] = alarm,
            None => self.alarms.push(alarm),
        }
        self.alarms.sort_by_key(|a| (a.hour, a.minute));
        println!("[CLOCK] alarm set");
        self.say(next, now);
    }

    /// Puts off or ends the alarm that is ringing.
    fn answer(&mut self, snooze: bool, now: Duration) {
        let Some(id) = self.ringing.take() else {
            return;
        };
        if id == TIMER_ID {
            println!("[CLOCK] stopped");
            return;
        }
        let Some(at) = self.alarms.iter().position(|a| a.id == id) else {
            return;
        };
        let alarm = &mut self.alarms[at];
        if snooze {
            if let Some(minutes) = alarms::snooze_left(alarm) {
                alarm.snoozed += 1;
                alarm.later = now.as_secs() + minutes * 60;
                println!("[CLOCK] snoozed");
            }
        } else {
            println!("[CLOCK] stopped");
            if alarm.delete {
                self.gone.push(self.alarms.remove(at).id);
            }
        }
    }

    /// The wheel by its place: in the editor the alarm's, else the timer's.
    fn wheel(&mut self, at: usize) -> Option<&mut Wheel> {
        match &mut self.draft {
            Some(draft) => {
                draft.moved = true;
                draft.wheels.get_mut(at)
            }
            None => self.wheels.get_mut(at),
        }
    }

    /// What a row of the editor is set to.
    fn set_alarm(&mut self, chosen: Message) {
        let Some(draft) = &mut self.draft else {
            return;
        };
        match chosen {
            Message::Open(row) => {
                draft.open = (draft.open != Some(row)).then_some(row);
                return;
            }
            Message::Repeat(repeat) => draft.set.repeat = repeat,
            Message::Tone(tone) => draft.set.tone = tone,
            Message::Snoozing(snooze) => draft.set.snooze = snooze,
            Message::DeleteAfter => {
                draft.set.delete = !draft.set.delete;
                return;
            }
            Message::Label(label) => {
                draft.set.label = label.chars().take(alarms::LABEL).collect();
                return;
            }
            Message::Month(month) => {
                draft.month = month;
                return;
            }
            Message::Day(day) => {
                draft.set.day = alarms::days_of(day);
                draft.set.repeat = 0;
            }
            _ => return,
        }
        // Chosen, so the list closes.
        draft.open = None;
    }

    fn set(&mut self, change: Change) {
        let Over::Settings(open) = &mut self.over else {
            return;
        };
        match change {
            Change::Open(row) => *open = (*open != Some(row)).then_some(row),
            // Chosen from a list, so it closes.
            Change::Tone(_) | Change::Duration(_) | Change::Week(_) | Change::TimerTone(_) => {
                *open = None;
            }
            Change::Volume(_) | Change::Gradual | Change::TimerGradual => {}
        }
        self.settings.change(change);
    }

    fn delete_selected(&mut self) {
        let Over::Select(chosen) = std::mem::take(&mut self.over) else {
            return;
        };
        self.alarms.retain(|a| !chosen.contains(&a.id));
        println!("[CLOCK] deleted {}", chosen.len());
        self.gone.extend(chosen);
    }

    pub(super) fn press(&mut self, chosen: Message, now: Duration) {
        match chosen {
            Message::Tab(at) => {
                self.over = Over::Nothing;
                self.tab = at;
                self.draft = None;
                self.choosing_city = false;
                println!("[CLOCK] {}", TABS[at]);
            }
            Message::StartStop => self.stopwatch.toggle(now),
            Message::Lap => {
                self.laps.insert(0, self.stopwatch.passed(now));
                self.laps.truncate(LAPS);
            }
            Message::Reset => {
                self.stopwatch = Run::default();
                self.laps.clear();
            }
            Message::TimerStart if self.set.is_zero() => {
                let [hours, minutes, seconds] = self.wheels.map(|w| u64::from(w.value));
                let length = hours * 3600 + minutes * 60 + seconds;
                self.start_timer(Duration::from_secs(length), now);
            }
            Message::TimerStart | Message::TimerPause => self.timer.toggle(now),
            Message::TimerCancel => {
                self.timer = Run::default();
                self.set = Duration::ZERO;
            }
            Message::Preset(at) => {
                self.start_timer(Duration::from_secs(PRESETS[at]), now);
            }
            Message::Step(at, steps) => {
                if let Some(wheel) = self.wheel(at) {
                    wheel.step(steps);
                }
            }
            Message::Roll(at, dy) => {
                if let Some(wheel) = self.wheel(at) {
                    wheel.roll(dy);
                }
            }
            Message::NewAlarm => self.edit(None, now),
            Message::Edit(at) => self.edit(Some(at), now),
            Message::Toggle(at) => {
                if let Some(alarm) = self.alarms.get_mut(at) {
                    alarm.on = !alarm.on;
                    println!("[CLOCK] alarm {}", if alarm.on { "on" } else { "off" });
                    alarm.next = alarms::next(alarm, now.as_secs(), self.zone);
                    let (on, next) = (alarm.on, alarm.next);
                    if on {
                        self.say(next, now);
                    }
                }
            }
            Message::Open(_)
            | Message::Repeat(_)
            | Message::Tone(_)
            | Message::Snoozing(_)
            | Message::DeleteAfter
            | Message::Label(_)
            | Message::Month(_)
            | Message::Day(_) => self.set_alarm(chosen),
            Message::SaveAlarm => self.save_alarm(now),
            Message::Snooze => self.answer(true, now),
            Message::Stop => self.answer(false, now),
            Message::Search(query) => self.query = query,
            Message::DeleteAlarm => {
                if let Some(at) = self.draft.take().and_then(|d| d.at)
                    && at < self.alarms.len()
                {
                    self.gone.push(self.alarms.remove(at).id);
                }
            }
            Message::Back => {
                println!("[CLOCK] back");
                self.over = Over::Nothing;
                self.draft = None;
                self.choosing_city = false;
            }
            Message::Menu => {
                self.over = Over::Menu;
                println!("[CLOCK] menu");
            }
            Message::CloseMenu => self.over = Over::Nothing,
            Message::ShowSettings => {
                self.over = Over::Settings(None);
                println!("[CLOCK] settings");
            }
            Message::Setting(change) => self.set(change),
            Message::EditList => {
                self.over = Over::Select(Vec::new());
                println!("[CLOCK] edit");
            }
            Message::Select(id) => {
                if let Over::Select(chosen) = &mut self.over {
                    match chosen.iter().position(|&c| c == id) {
                        Some(at) => {
                            chosen.remove(at);
                        }
                        None => chosen.push(id),
                    }
                }
            }
            Message::DeleteSelected => self.delete_selected(),
            Message::Cities => {
                self.choosing_city = true;
                self.query.clear();
            }
            Message::AddCity(city) => {
                if !self.cities.contains(&city) {
                    self.cities.push(city);
                }
                self.choosing_city = false;
            }
            Message::RemoveCity(at) => {
                if at < self.cities.len() {
                    self.cities.remove(at);
                }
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
    use crate::STOPWATCH;

    fn tap(app: &mut Clock, chosen: Message, now: Duration) {
        app.press(chosen, now);
        app.look(now);
    }

    const SECOND: Duration = Duration::from_secs(1);
    const START: Duration = Duration::from_secs(1000);

    #[test]
    fn the_stopwatch_only_counts_while_running() {
        let mut app = Clock::default();
        tap(&mut app, Message::Tab(STOPWATCH), START);
        tap(&mut app, Message::StartStop, START);
        tap(&mut app, Message::Lap, START + SECOND);
        tap(&mut app, Message::StartStop, START + 2 * SECOND);
        assert_eq!(app.stopwatch.passed(START + 9 * SECOND), 2 * SECOND);
        assert_eq!(app.laps, [SECOND]);
    }

    #[test]
    fn the_timer_runs_for_what_the_wheels_say_and_rings_once() {
        let mut app = Clock::default();
        tap(&mut app, Message::Step(1, -5), START);
        tap(&mut app, Message::Step(2, 10), START);
        tap(&mut app, Message::TimerStart, START);
        assert_eq!(app.rings_at(), Some(START + 10 * SECOND));
        assert!(app.look(START + 9 * SECOND).is_empty());
        assert_eq!(app.look(START + 11 * SECOND).len(), 1);
        assert_eq!(app.ringing, Some(TIMER_ID));
        app.press(Message::Stop, START + 11 * SECOND);
        assert!(app.ringing.is_none());
        assert!(app.look(START + 12 * SECOND).is_empty());
        assert!(app.set.is_zero());
    }

    #[test]
    fn a_stopped_application_takes_up_where_it_was() {
        let mut app = Clock::default();
        tap(&mut app, Message::StartStop, START);
        tap(&mut app, Message::Lap, START + SECOND);
        tap(&mut app, Message::Preset(1), START);
        tap(&mut app, Message::NewAlarm, START);
        tap(&mut app, Message::SaveAlarm, START);
        tap(&mut app, Message::AddCity(3), START);

        let mut again = Clock::default();
        again.restore(&app.state());
        assert_eq!(again.state(), app.state());
        assert_eq!(again.rings_at(), Some(START + 180 * SECOND));
        assert_eq!((again.alarms.len(), again.cities.len()), (1, 1));
        // Late enough for both.
        let due = again.look(Duration::from_secs(again.alarms[0].next + 500));
        assert_eq!(due.len(), 2);
        let at = Duration::from_secs(again.alarms[0].next);
        tap(&mut again, Message::Snooze, at);
        assert!(again.alarms[0].later > 0 && again.ringing.is_none());
    }

    #[test]
    fn hours_are_shown_once_there_are_any() {
        assert_eq!(span(Duration::from_secs(3661)), "1:01:01");
    }
}
