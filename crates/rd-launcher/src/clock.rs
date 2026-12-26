//! Turning a time into what the home screen says.

/// Time and date in UTC, from seconds since 1970.
pub fn clock(seconds: u64) -> (String, String) {
    const WEEKDAYS: [&str; 7] = [
        "Thursday",
        "Friday",
        "Saturday",
        "Sunday",
        "Monday",
        "Tuesday",
        "Wednesday",
    ];
    const MONTHS: [&str; 12] = [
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
    let days = seconds / 86_400;
    let time = format!("{:02}:{:02}", seconds / 3600 % 24, seconds / 60 % 60);

    // Howard Hinnant's civil-from-days, for years counted from March.
    let shifted = days + 719_468;
    let of_era = shifted % 146_097;
    let year_of_era = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * of_year + 2) / 153;
    let day = of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = (shifted_month + 2) % 12;

    let weekday = WEEKDAYS[(days % 7) as usize];
    (time, format!("{weekday}, {day} {}", MONTHS[month as usize]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clock_reads_the_calendar() {
        assert_eq!(clock(0), ("00:00".into(), "Thursday, 1 January".into()));
        // A leap day, 2028-02-29 13:05 UTC.
        assert_eq!(
            clock(1_835_442_300),
            ("13:05".into(), "Tuesday, 29 February".into())
        );
    }
}
