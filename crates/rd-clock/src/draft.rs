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

    /// "Ring in 7 hours 5 minutes", counting a started minute as whole.
    pub(super) fn until(&self, now: u64, zone: i32) -> String {
        let minutes = self.alarm(now, zone).next.saturating_sub(now).div_ceil(60);
        let (days, hours, minutes) = (minutes / 1440, minutes / 60 % 24, minutes % 60);
        let part = |n: u64, unit: &str| match n {
            0 => String::new(),
            1 => format!(" 1 {unit}"),
            _ => format!(" {n} {unit}s"),
        };
        let [days, hours, minutes] = [
            part(days, "day"),
            part(hours, "hour"),
            part(minutes, "minute"),
        ];
        format!("Ring in{days}{hours}{minutes}")
    }
}
