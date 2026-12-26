//! Dates as the App writes them. Times are seconds since 1970.

use std::time::{SystemTime, UNIX_EPOCH};

use crate::i18n::{t, tf};

/// Taiwan has no summer time; the first version only speaks Traditional Chinese.
const OFFSET: i64 = 8 * 3600;
const DAY: i64 = 86400;

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs() as i64)
}

/// Year, month and day of a count of days since 1970 (Howard Hinnant's algorithm).
fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(month <= 2), month, day)
}

/// `2026-12-27`
pub fn date(at: i64) -> String {
    let (year, month, day) = civil((at + OFFSET).div_euclid(DAY));
    format!("{year}-{month:02}-{day:02}")
}

/// `09:05:00`
pub fn clock(at: i64) -> String {
    duration((at + OFFSET).rem_euclid(DAY))
}

pub fn date_and_clock(at: i64) -> String {
    format!("{} {}", date(at), clock(at))
}

/// Hours, minutes and seconds of a length of time.
pub fn duration(seconds: i64) -> String {
    format!("{:02}:{:02}:{:02}", seconds / 3600, seconds / 60 % 60, seconds % 60)
}

/// Time of a message: only the clock today, with the day before that.
pub fn stamp(at: i64) -> String {
    let day = |at: i64| (at + OFFSET).div_euclid(DAY);
    match day(now()) - day(at) {
        0 => clock(at),
        1 => format!("{} {}", t("yesterday"), clock(at)),
        _ => {
            let (year, month, day) = civil(day(at));
            format!("{year}/{month}/{day} {}", clock(at))
        }
    }
}

/// `3 天前`
pub fn ago(at: i64) -> String {
    let seconds = now() - at;
    let units = [("years", 31_536_000), ("months", 2_592_000), ("weeks", 604_800), ("days", DAY), ("hours", 3600), ("minutes", 60), ("seconds", 1)];
    if seconds.abs() > 10 {
        let side = if seconds < 0 { "later" } else { "ago" };
        for (unit, length) in units {
            let count = seconds.abs() / length;
            if count >= 1 {
                return tf(&format!("{unit}-{side}"), &[&count.to_string()]);
            }
        }
    }
    t("just-now")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_are_in_taiwan_time() {
        assert_eq!(date(0), "1970-01-01");
        assert_eq!(date_and_clock(1_798_300_800), "2026-12-27 00:00:00");
        assert_eq!(date_and_clock(951_782_400), "2000-02-29 08:00:00");
    }

    #[test]
    fn lengths_have_two_digits() {
        assert_eq!(duration(3725), "01:02:05");
    }
}
