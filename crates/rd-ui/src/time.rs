//! The time and date as the system shows them.

use std::time::{SystemTime, UNIX_EPOCH};

/// The time and date now, `offset` minutes ahead of UTC.
pub fn now(offset: i32) -> (String, String) {
    let passed = SystemTime::now().duration_since(UNIX_EPOCH);
    let seconds = passed.map_or(0, |passed| passed.as_secs());
    clock(seconds.saturating_add_signed(i64::from(offset) * 60))
}

/// As zones are written: `UTC+05:30`.
pub fn offset_name(offset: i32) -> String {
    let sign = if offset < 0 { '−' } else { '+' };
    let minutes = offset.unsigned_abs();
    match minutes {
        0 => "UTC".into(),
        _ => format!("UTC{sign}{:02}:{:02}", minutes / 60, minutes % 60),
    }
}

/// The time zone the user has chosen, in minutes ahead of UTC; UTC if it cannot be asked.
#[cfg(target_os = "linux")]
pub fn offset() -> i32 {
    use rd_interfaces::config::{Get, NAME, TIME_OFFSET};
    let chosen = rd_service::connect(NAME).ok().and_then(|mut config| {
        let found = config.invoke::<Get>(&TIME_OFFSET.into());
        found.ok().flatten()
    });
    let offset = chosen.and_then(|text| text.parse().ok()).unwrap_or(0);
    offset.clamp(-14 * 60, 14 * 60)
}

#[cfg(not(target_os = "linux"))]
pub fn offset() -> i32 {
    0
}

/// Changes the time zone, and has every window redraw. For system programs.
#[cfg(target_os = "linux")]
pub fn choose(offset: i32) -> Result<(), rd_service::Error> {
    use rd_interfaces::config::{NAME, Set, TIME_OFFSET};
    use rd_interfaces::window;
    rd_service::connect(NAME)?.invoke::<Set>(&(TIME_OFFSET.into(), offset.to_string()))?;
    rd_service::connect(window::NAME)?.invoke::<window::Restyle>(&())?;
    Ok(())
}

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
