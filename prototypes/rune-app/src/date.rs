//! Calendar dates as plain `YYYY-MM-DD` values, matching what the web app stores (`isoDate()`).
//!
//! No time zones and no dependencies: a [`Date`] is a day number plus conversions. "Today" in the
//! user's time zone is read in `lib.rs` through Rune's `LocalTime`.

use std::fmt;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Date {
    /// Days since 1970-01-01 (proleptic Gregorian).
    days: i64,
}

const MONTHS: [&str; 12] =
    ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

impl Date {
    pub fn from_ymd(y: i32, m: u32, d: u32) -> Option<Date> {
        if !(1..=12).contains(&m) || d == 0 || d > days_in_month(y, m) {
            return None;
        }
        // Howard Hinnant's days_from_civil.
        let y = i64::from(y) - i64::from(m <= 2);
        let era = y.div_euclid(400);
        let yoe = y.rem_euclid(400);
        let mp = (i64::from(m) + 9) % 12;
        let doy = (153 * mp + 2) / 5 + i64::from(d) - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        Some(Date { days: era * 146_097 + doe - 719_468 })
    }

    pub fn ymd(self) -> (i32, u32, u32) {
        let z = self.days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z.rem_euclid(146_097);
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
        let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
        let y = (yoe + era * 400 + i64::from(m <= 2)) as i32;
        (y, m, d)
    }

    pub fn parse(s: &str) -> Option<Date> {
        let b = s.as_bytes();
        if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
            return None;
        }
        Date::from_ymd(s[0..4].parse().ok()?, s[5..7].parse().ok()?, s[8..10].parse().ok()?)
    }

    pub fn add_days(self, n: i64) -> Date {
        Date { days: self.days + n }
    }

    /// `other - self` in whole days.
    pub fn days_until(self, other: Date) -> i64 {
        other.days - self.days
    }

    /// 0 = Monday … 6 = Sunday.
    pub fn weekday(self) -> usize {
        // 1970-01-01 was a Thursday (index 3).
        (self.days + 3).rem_euclid(7) as usize
    }

    pub fn weekday_name(self) -> &'static str {
        WEEKDAYS[self.weekday()]
    }

    /// The Monday of this date's week.
    pub fn monday(self) -> Date {
        self.add_days(-(self.weekday() as i64))
    }

    pub fn day_of_month(self) -> u32 {
        self.ymd().2
    }

    /// "17 Dec".
    pub fn short(self) -> String {
        let (_, m, d) = self.ymd();
        format!("{d} {}", MONTHS[(m - 1) as usize])
    }

    /// "Thu, 17 Dec 2026".
    pub fn long(self) -> String {
        let (y, _, _) = self.ymd();
        format!("{}, {} {y}", self.weekday_name(), self.short())
    }

    /// "December".
    pub fn month_name(self) -> &'static str {
        const FULL: [&str; 12] = [
            "January", "February", "March", "April", "May", "June", "July", "August", "September", "October",
            "November", "December",
        ];
        FULL[(self.ymd().1 - 1) as usize]
    }

    /// "Friday 18 December" (the web app's `formatPrettyDate`).
    pub fn pretty(self) -> String {
        const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
        const FULL: [&str; 12] = [
            "January", "February", "March", "April", "May", "June", "July", "August", "September", "October",
            "November", "December",
        ];
        let (_, m, d) = self.ymd();
        format!("{} {d} {}", DAYS[self.weekday()], FULL[(m - 1) as usize])
    }

    /// The 1st of this date's month.
    pub fn first_of_month(self) -> Date {
        self.add_days(-i64::from(self.day_of_month() - 1))
    }

    pub fn days_in_month(self) -> u32 {
        let (y, m, _) = self.ymd();
        days_in_month(y, m)
    }

    /// `addMonths`: same day of the month, clamped to the target month's length.
    pub fn add_months(self, n: i32) -> Date {
        let (y, m, d) = self.ymd();
        let total = y * 12 + (m as i32 - 1) + n;
        let (y, m) = (total.div_euclid(12), total.rem_euclid(12) as u32 + 1);
        Date::from_ymd(y, m, d.min(days_in_month(y, m))).expect("valid month")
    }

    /// "December 2026".
    pub fn month_title(self) -> String {
        const FULL: [&str; 12] = [
            "January", "February", "March", "April", "May", "June", "July", "August", "September", "October",
            "November", "December",
        ];
        let (y, m, _) = self.ymd();
        format!("{} {y}", FULL[(m - 1) as usize])
    }

    /// Days since 1970-01-01.
    pub fn unix_days(self) -> i64 {
        self.days
    }

    pub fn from_unix_secs(secs: i64) -> Date {
        Date { days: secs.div_euclid(86_400) }
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (y, m, d) = self.ymd();
        write!(f, "{y:04}-{m:02}-{d:02}")
    }
}

fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        _ => 28,
    }
}

/// Same wording as `dueLabel` in `src/lib/dates.ts`.
pub fn due_label(due: Date, today: Date) -> String {
    let diff = today.days_until(due);
    match diff {
        0 => "Due today".into(),
        1 => "Due tomorrow".into(),
        -1 => "1 day overdue".into(),
        d if d < 0 => format!("{} days overdue", -d),
        d if d < 7 => format!("Due {}", due.weekday_name()),
        _ => format!("Due {}", due.short()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_formats() {
        let d = Date::parse("2026-12-17").unwrap();
        assert_eq!(d.to_string(), "2026-12-17");
        assert_eq!(d.weekday_name(), "Thu");
        assert_eq!(d.short(), "17 Dec");
        assert_eq!(d.long(), "Thu, 17 Dec 2026");
        assert_eq!(Date::parse("1970-01-01").unwrap().weekday_name(), "Thu");
        assert_eq!(Date::parse("2000-02-29").unwrap().add_days(1).to_string(), "2000-03-01");
        assert_eq!(Date::parse("2026-12-31").unwrap().add_days(1).to_string(), "2027-01-01");
        assert_eq!(Date::parse("1969-12-31").unwrap().days_until(Date::parse("1970-01-01").unwrap()), 1);
    }

    #[test]
    fn rejects_bad_dates() {
        for bad in ["", "2026-13-01", "2026-02-30", "2026/12/17", "26-12-17", "2026-1-1"] {
            assert!(Date::parse(bad).is_none(), "{bad}");
        }
        assert!(Date::parse("2024-02-29").is_some());
        assert!(Date::parse("2100-02-29").is_none());
    }

    #[test]
    fn due_labels_match_the_web_app() {
        let t = Date::parse("2026-12-17").unwrap(); // Thursday
        let l = |s: &str| due_label(Date::parse(s).unwrap(), t);
        assert_eq!(l("2026-12-17"), "Due today");
        assert_eq!(l("2026-12-18"), "Due tomorrow");
        assert_eq!(l("2026-12-16"), "1 day overdue");
        assert_eq!(l("2026-12-10"), "7 days overdue");
        assert_eq!(l("2026-12-20"), "Due Sun");
        assert_eq!(l("2026-12-23"), "Due Wed");
        assert_eq!(l("2026-12-24"), "Due 24 Dec");
    }

    #[test]
    fn month_helpers() {
        let d = Date::parse("2026-12-17").unwrap();
        assert_eq!(d.first_of_month().to_string(), "2026-12-01");
        assert_eq!(d.days_in_month(), 31);
        assert_eq!(d.first_of_month().weekday(), 1, "1 Dec 2026 is a Tuesday");
        assert_eq!(d.add_months(1).to_string(), "2027-01-17");
        assert_eq!(d.add_months(-12).to_string(), "2025-12-17");
        assert_eq!(Date::parse("2026-01-31").unwrap().add_months(1).to_string(), "2026-02-28", "clamps");
        assert_eq!(Date::parse("2024-03-31").unwrap().add_months(-1).to_string(), "2024-02-29");
        assert_eq!(d.month_title(), "December 2026");
    }

    #[test]
    fn week_helpers() {
        let thu = Date::parse("2026-12-17").unwrap();
        assert_eq!(thu.monday().to_string(), "2026-12-14");
        assert_eq!(thu.monday().monday(), thu.monday());
        assert_eq!(Date::parse("2026-12-20").unwrap().monday().to_string(), "2026-12-14", "Sunday belongs to the week before");
        assert_eq!(thu.day_of_month(), 17);
    }
}
