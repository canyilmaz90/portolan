//! Sim time: days since 1 January 1490 on a 365-day calendar with no leap years, so date math is integer math.

pub const START_YEAR: u32 = 1490;
pub const DAYS_PER_YEAR: u32 = 365;

const MONTH_LENGTHS: [u32; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
/// The day of the year each month starts on.
const MONTH_STARTS: [u32; 12] = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
const MONTH_NAMES: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Date {
    pub year: u32,
    /// 1 to 12.
    pub month: u32,
    /// 1 to 31.
    pub day: u32,
}

pub fn date_of(days: u32) -> Date {
    let mut rest = days % DAYS_PER_YEAR;
    let mut month = 0;
    while rest >= MONTH_LENGTHS[month] {
        rest -= MONTH_LENGTHS[month];
        month += 1;
    }
    Date { year: START_YEAR + days / DAYS_PER_YEAR, month: month as u32 + 1, day: rest + 1 }
}

/// The sim day of a date.
pub fn day_of(date: Date) -> u32 {
    (date.year - START_YEAR) * DAYS_PER_YEAR + MONTH_STARTS[date.month as usize - 1] + date.day - 1
}

pub fn is_first_of_month(days: u32) -> bool {
    MONTH_STARTS.contains(&(days % DAYS_PER_YEAR))
}

pub fn is_first_of_year(days: u32) -> bool {
    days.is_multiple_of(DAYS_PER_YEAR)
}

/// For example "1 Feb 1490".
pub fn format(days: u32) -> String {
    let d = date_of(days);
    format!("{} {} {}", d.day, MONTH_NAMES[d.month as usize - 1], d.year)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_from_the_first_of_january_1490() {
        assert_eq!(date_of(0), Date { year: 1490, month: 1, day: 1 });
        assert_eq!(format(31), "1 Feb 1490");
        assert_eq!(format(364), "31 Dec 1490");
        assert_eq!(format(365), "1 Jan 1491");
        assert_eq!(format(365 * 10 + 59), "1 Mar 1500");
    }

    #[test]
    fn a_year_has_twelve_firsts_of_the_month_and_one_new_year() {
        assert_eq!((0..DAYS_PER_YEAR).filter(|&d| is_first_of_month(d)).count(), 12);
        assert!((0..DAYS_PER_YEAR * 3).filter(|&d| is_first_of_year(d)).eq([0, 365, 730]));
    }

    #[test]
    fn day_of_undoes_date_of() {
        assert!((0..DAYS_PER_YEAR * 2).all(|d| day_of(date_of(d)) == d));
        assert!((0..DAYS_PER_YEAR * 2).all(|d| is_first_of_month(d) == (date_of(d).day == 1)));
    }
}
