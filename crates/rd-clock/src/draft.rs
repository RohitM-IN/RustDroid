//! The alarm being made or changed.

use crate::alarms::{self, Alarm};
use crate::date::date_of;
use crate::wheels::Wheel;
use rd_sdk::design::Date;

/// The rows of the editor that open.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Row {
    Repeat,
    Date,
    Label,
    Tone,
    Snooze,
}

#[derive(Clone, PartialEq)]
pub(super) struct Draft {
    /// Its place in the list; none for a new one.
    pub(super) at: Option<usize>,
    /// Twelve, one, two and so on, then minutes, then before or after noon.
    pub(super) wheels: [Wheel; 3],
    /// What the other rows are set to.
    pub(super) set: Alarm,
    /// The wheels have been turned by hand.
    pub(super) moved: bool,
    pub(super) open: Option<Row>,
    /// The month the calendar shows.
    pub(super) month: Date,
}

impl Draft {
    /// Of `alarm`, on the day `today`.
    pub(super) fn of(at: Option<usize>, alarm: Alarm, today: u64) -> Self {
        let day = alarm.day.max(today);
        Self {
            at,
            wheels: [
                Wheel::new(alarm.hour % 12, 12),
                Wheel::new(alarm.minute, 60),
                Wheel::new(alarm.hour / 12, 2),
            ],
            set: alarm,
            moved: false,
            open: None,
            month: date_of(day),
        }
    }

    pub(super) fn time(&self) -> (u32, u32) {
        let [hour, minute, half] = self.wheels.map(|wheel| wheel.value);
        (hour + 12 * half, minute)
    }

    /// The alarm as it would be saved at `now`.
    pub(super) fn alarm(&self, now: u64, zone: i32) -> Alarm {
        let (hour, minute) = self.time();
        let mut alarm = Alarm {
            hour,
            minute,
            on: true,
            snoozed: 0,
            later: 0,
            ..self.set.clone()
        };
        alarm.next = alarms::next(&alarm, now, zone);
        alarm
    }

    /// "Ring in 7 hours 5 minutes".
    pub(super) fn until(&self, now: u64, zone: i32) -> String {
        let next = self.alarm(now, zone).next;
        format!("Ring in {}", alarms::span_until(next, now))
    }

    /// A new alarm whose wheels have not been touched offers the next minute after `local`,
    /// so that it is not saved for one already begun, and so for the next day.
    pub(super) fn follow(&mut self, local: u64) {
        if self.at.is_some() || self.moved {
            return;
        }
        let (hour, minute) = next_minute(local);
        let values = [hour % 12, minute, hour / 12];
        for (wheel, value) in self.wheels.iter_mut().zip(values) {
            wheel.value = value;
        }
    }
}

/// The hour and minute that begin next after `local`, seconds since 1970.
pub(super) fn next_minute(local: u64) -> (u32, u32) {
    let soon = local + 60;
    ((soon / 3600 % 24) as u32, (soon / 60 % 60) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_untouched_new_alarm_stays_ahead_of_the_time() {
        let offered = |local| {
            let (hour, minute) = next_minute(local);
            Alarm {
                hour,
                minute,
                ..Alarm::default()
            }
        };
        let mut draft = Draft::of(None, offered(7 * 3600), 0);
        draft.follow(7 * 3600 + 90);
        assert_eq!(draft.time(), (7, 2));
        assert_eq!(draft.until(7 * 3600 + 90, 0), "Ring in 1 minute");
        draft.moved = true;
        draft.follow(9 * 3600);
        assert_eq!(draft.time(), (7, 2));
    }
}
