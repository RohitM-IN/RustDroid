//! Days counted from 1970, and the dates they are.

use rd_sdk::civil;
use rd_sdk::design::Date;

pub(super) fn date_of(day: u64) -> Date {
    let (year, month, day) = civil(day * 86_400);
    Date {
        year: year as u32,
        month: month as u32,
        day: day as u32,
    }
}

/// The other way round: Howard Hinnant's days-from-civil.
pub(super) fn days_of(date: Date) -> u64 {
    let month = u64::from(date.month);
    let year = u64::from(date.year) - u64::from(month <= 2);
    let (era, of_era) = (year / 400, year % 400);
    let shifted = if month > 2 { month - 3 } else { month + 9 };
    let of_year = (153 * shifted + 2) / 5 + u64::from(date.day) - 1;
    let of_era = of_era * 365 + of_era / 4 - of_era / 100 + of_year;
    (era * 146_097 + of_era).saturating_sub(719_468)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_and_its_date_go_both_ways() {
        for day in [0, 59, 365, 20_818, 21_243] {
            assert_eq!(days_of(date_of(day)), day);
        }
    }
}
