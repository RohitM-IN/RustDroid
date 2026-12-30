//! What one step less and one more make of a time or a date, for the parts that set them.

/// A day of the calendar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Date {
    pub year: u32,
    /// From 1.
    pub month: u32,
    /// From 1.
    pub day: u32,
}

const DAY: u32 = 24 * 60;

/// A name, what is shown, and what a step down and a step up give.
type Step<T> = (&'static str, String, T, T);

/// Each of the two goes round by itself, leaving the other as it is.
pub(super) fn time(minutes: u32) -> [Step<u32>; 2] {
    let (hour, minute) = (minutes % DAY / 60, minutes % 60);
    let at = |hour: u32, minute: u32| hour % 24 * 60 + minute % 60;
    [
        (
            "Hour",
            format!("{hour:02}"),
            at(hour + 23, minute),
            at(hour + 1, minute),
        ),
        (
            "Minute",
            format!("{minute:02}"),
            at(hour, minute + 59),
            at(hour, minute + 1),
        ),
    ]
}

fn days(year: u32, month: u32) -> u32 {
    match month {
        4 | 6 | 9 | 11 => 30,
        2 if year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400)) => {
            29
        }
        2 => 28,
        _ => 31,
    }
}

pub(super) const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// How many days of the week before the month begins, Monday being the first, and how many
/// days the month has.
pub(super) fn month(year: u32, month: u32) -> (u32, u32) {
    let month = month.clamp(1, 12);
    // Sakamoto's way, which counts from a Sunday.
    let shift = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4][month as usize - 1];
    let year_of = if month < 3 { year.max(1) - 1 } else { year };
    let sunday = (year_of + year_of / 4 - year_of / 100 + year_of / 400 + shift + 1) % 7;
    ((sunday + 6) % 7, days(year, month))
}

pub(super) fn date(date: Date) -> [Step<Date>; 3] {
    let Date { year, month, day } = date;
    let month = month.clamp(1, 12);
    let at = |year, month, day: u32| Date {
        year,
        month,
        day: day.min(days(year, month)),
    };
    let most = days(year, month);
    [
        (
            "Year",
            year.to_string(),
            at(year.saturating_sub(1), month, day),
            at(year + 1, month, day),
        ),
        (
            "Month",
            format!("{month:02}"),
            at(year, (month + 10) % 12 + 1, day),
            at(year, month % 12 + 1, day),
        ),
        (
            "Day",
            format!("{day:02}"),
            at(year, month, if day <= 1 { most } else { day - 1 }),
            at(year, month, if day >= most { 1 } else { day + 1 }),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(year: u32, month: u32, day: u32) -> Date {
        Date { year, month, day }
    }

    #[test]
    fn hours_and_minutes_go_round_apart() {
        let [hour, minute] = time(0);
        assert_eq!((hour.2, hour.3), (23 * 60, 60));
        assert_eq!((minute.2, minute.3), (59, 1));
    }

    #[test]
    fn a_month_begins_on_its_day_of_the_week() {
        // 1 January 2027 is a Friday, and 1 March 2028 a Wednesday.
        assert_eq!(month(2027, 1), (4, 31));
        assert_eq!(month(2028, 3), (2, 31));
        assert_eq!(month(2028, 2), (1, 29));
    }

    #[test]
    fn a_day_the_month_lacks_becomes_its_last() {
        let [year, month, day] = date(of(2028, 1, 31));
        assert_eq!(month.3, of(2028, 2, 29));
        assert_eq!(month.2, of(2028, 12, 31));
        assert_eq!(year.3, of(2029, 1, 31));
        assert_eq!(day.3, of(2028, 1, 1));
    }
}
