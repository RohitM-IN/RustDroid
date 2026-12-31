//! Alarms: what one holds, when it is next due and how it is kept.

pub(super) use crate::date::days_of;

/// The system's number of the first of them. The one below is the timer's.
const FIRST: u32 = 2;
/// The system allows an application 16.
pub(super) const MOST: usize = 15;
/// How late an alarm is still rung, in seconds: the device may have been off.
const LATE: u64 = 600;
/// The longest name one has, in characters.
pub(super) const LABEL: usize = 40;

pub(super) const REPEATS: [&str; 4] = ["Once", "Every day", "Mon to Fri", "Weekends"];
pub(super) const TONES: [&str; 3] = ["Beeps", "Chime", "Pulse"];
/// What each is called, how many times it rings again and after how many minutes.
pub(super) const SNOOZES: [(&str, u32, u64); 3] = [
    ("5 times, 5 min apart", 5, 5),
    ("3 times, 10 min apart", 3, 10),
    ("Off", 0, 0),
];

#[derive(Clone, PartialEq, Debug, Default)]
pub(super) struct Alarm {
    /// What the system knows it by.
    pub(super) id: u32,
    pub(super) hour: u32,
    pub(super) minute: u32,
    /// By its place in [`REPEATS`].
    pub(super) repeat: usize,
    pub(super) on: bool,
    /// When it is next due, in seconds since 1970.
    pub(super) next: u64,
    /// The day chosen for one that rings once, counted from 1970; nought for the first there is.
    pub(super) day: u64,
    pub(super) label: String,
    /// By its place in [`TONES`].
    pub(super) tone: usize,
    /// Removed once stopped.
    pub(super) delete: bool,
    /// By its place in [`SNOOZES`].
    pub(super) snooze: usize,
    /// How often it has been put off since it last began, and until when; nought if it is not.
    pub(super) snoozed: u32,
    pub(super) later: u64,
}

/// The first time after `now` that the alarm is due, `zone` minutes ahead of UTC.
pub(super) fn next(alarm: &Alarm, now: u64, zone: i32) -> u64 {
    let ahead = i64::from(zone) * 60;
    let local = now.saturating_add_signed(ahead);
    let time = u64::from(alarm.hour * 3600 + alarm.minute * 60);
    let at = |day: u64| (day * 86_400 + time).saturating_add_signed(-ahead);
    if alarm.repeat == 0 && alarm.day * 86_400 + time > local {
        return at(alarm.day);
    }
    (local / 86_400..)
        .take(9)
        .find(|&day| {
            // 0 is Sunday; 1970 began on a Thursday.
            let weekday = (day + 4) % 7;
            let wanted = match alarm.repeat {
                2 => (1..=5).contains(&weekday),
                3 => weekday == 0 || weekday == 6,
                _ => true,
            };
            wanted && day * 86_400 + time > local
        })
        .map_or(0, at)
}

/// "1 day 2 hours 5 minutes", from `now` to `at`, counting a started minute as whole.
pub(super) fn span_until(at: u64, now: u64) -> String {
    let minutes = at.saturating_sub(now).div_ceil(60).max(1);
    let (days, hours, minutes) = (minutes / 1440, minutes / 60 % 24, minutes % 60);
    let part = |n: u64, unit: &str| match n {
        0 => None,
        1 => Some(format!("1 {unit}")),
        _ => Some(format!("{n} {unit}s")),
    };
    let parts = [
        part(days, "day"),
        part(hours, "hour"),
        part(minutes, "minute"),
    ];
    parts.into_iter().flatten().collect::<Vec<_>>().join(" ")
}

/// Takes in that it is `now`. `true` if the alarm is to ring.
pub(super) fn due(alarm: &mut Alarm, now: u64, zone: i32) -> bool {
    if alarm.later > 0 && now >= alarm.later {
        let ring = now - alarm.later < LATE;
        alarm.later = 0;
        return ring;
    }
    if !alarm.on || now < alarm.next {
        return false;
    }
    let ring = now - alarm.next < LATE;
    alarm.snoozed = 0;
    if alarm.repeat == 0 {
        alarm.on = false;
    } else {
        alarm.next = next(alarm, now, zone);
    }
    ring
}

/// When the system is to open the application for it, if at all.
pub(super) fn wakes(alarm: &Alarm) -> Option<u64> {
    let next = alarm.on.then_some(alarm.next);
    let later = (alarm.later > 0).then_some(alarm.later);
    next.into_iter().chain(later).min()
}

/// How often it can still be put off, and by how many minutes.
pub(super) fn snooze_left(alarm: &Alarm) -> Option<u64> {
    let (_, times, minutes) = SNOOZES[alarm.snooze];
    (alarm.snoozed < times).then_some(minutes)
}

/// A number no alarm of the list has.
pub(super) fn free_id(alarms: &[Alarm]) -> Option<u32> {
    (FIRST..FIRST + MOST as u32).find(|id| alarms.iter().all(|a| a.id != *id))
}

/// Hours from 1 to 12, and whether it is before or after noon.
pub(super) fn twelve(hour: u32) -> (u32, &'static str) {
    let half = if hour < 12 { "AM" } else { "PM" };
    ((hour + 11) % 12 + 1, half)
}

/// One word, with the name in hexadecimal so that it holds no space or comma.
pub(super) fn write(alarm: &Alarm) -> String {
    let label: String = alarm.label.bytes().map(|b| format!("{b:02x}")).collect();
    let numbers = [
        u64::from(alarm.id),
        u64::from(alarm.hour),
        u64::from(alarm.minute),
        alarm.repeat as u64,
        u64::from(alarm.on),
        alarm.next,
        alarm.day,
        alarm.tone as u64,
        u64::from(alarm.delete),
        alarm.snooze as u64,
        u64::from(alarm.snoozed),
        alarm.later,
    ];
    let numbers: Vec<String> = numbers.iter().map(u64::to_string).collect();
    format!("{},{label}", numbers.join(","))
}

pub(super) fn read(word: &str) -> Option<Alarm> {
    let mut parts = word.split(',');
    let mut number = || parts.next()?.parse::<u64>().ok();
    let mut alarm = Alarm {
        id: number()? as u32,
        hour: number()? as u32,
        minute: number()? as u32,
        repeat: number()? as usize,
        on: number()? == 1,
        next: number()?,
        day: number()?,
        tone: number()? as usize,
        delete: number()? == 1,
        snooze: number()? as usize,
        snoozed: number()? as u32,
        later: number()?,
        label: String::new(),
    };
    let hex = parts.next()?.as_bytes();
    let bytes = hex
        .chunks(2)
        .filter_map(|two| u8::from_str_radix(std::str::from_utf8(two).ok()?, 16).ok());
    alarm.label = String::from_utf8(bytes.collect()).ok()?;
    let sound = alarm.hour < 24
        && alarm.minute < 60
        && alarm.repeat < REPEATS.len()
        && alarm.tone < TONES.len()
        && alarm.snooze < SNOOZES.len();
    sound.then_some(alarm)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(hour: u32, repeat: usize) -> Alarm {
        Alarm {
            id: FIRST,
            hour,
            repeat,
            on: true,
            ..Alarm::default()
        }
    }

    #[test]
    fn an_alarm_is_next_due_on_a_day_it_repeats_or_the_one_chosen() {
        // Thursday, 1 January 1970.
        assert_eq!(next(&at(7, 0), 0, 0), 7 * 3600);
        assert_eq!(next(&at(7, 0), 8 * 3600, 0), 86_400 + 7 * 3600);
        // The weekend begins on Saturday, two days on.
        assert_eq!(next(&at(7, 3), 0, 0), 2 * 86_400 + 7 * 3600);
        // Weekdays go from Friday to Monday.
        assert_eq!(next(&at(7, 2), 86_400 + 8 * 3600, 0), 4 * 86_400 + 7 * 3600);
        assert_eq!(next(&at(7, 0), 0, 330), 3600 + 1800);
        let dated = Alarm { day: 5, ..at(7, 0) };
        assert_eq!(next(&dated, 0, 0), 5 * 86_400 + 7 * 3600);
    }

    #[test]
    fn one_alarm_rings_once_and_a_long_missed_one_not_at_all() {
        let mut once = at(7, 0);
        once.next = 100;
        assert!(!due(&mut once, 99, 0));
        assert!(due(&mut once, 100, 0));
        assert!(!once.on);
        once.later = 400;
        assert_eq!(wakes(&once), Some(400));
        assert!(due(&mut once, 400, 0));
        assert_eq!(wakes(&once), None);
        let mut daily = at(7, 1);
        daily.next = 100;
        assert!(!due(&mut daily, 100 + LATE, 0));
        assert!(daily.on && daily.next > 100 + LATE);
    }

    #[test]
    fn an_alarm_is_read_as_it_was_written() {
        let alarm = Alarm {
            label: "Film, at 7".into(),
            delete: true,
            ..at(23, 2)
        };
        assert_eq!(read(&write(&alarm)), Some(alarm));
        assert_eq!(read("2,24,0,0,1,0,0,0,0,0,0,0,"), None);
        let halves = [twelve(0), twelve(12), twelve(13)];
        assert_eq!(halves, [(12, "AM"), (12, "PM"), (1, "PM")]);
    }
}
