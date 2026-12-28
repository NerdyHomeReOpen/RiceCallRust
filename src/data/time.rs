//! Dates as the App writes them. Times are seconds since 1970.

use std::{
    sync::atomic::{AtomicI64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use crate::i18n::{t, tf};

/// Taiwan has no summer time; the first version only speaks Traditional Chinese.
const OFFSET: i64 = 8 * 3600;
const DAY: i64 = 86400;

/// Milliseconds between the clock of the computer and the one that is shown, for pictures of a certain day.
static SHIFT: AtomicI64 = AtomicI64::new(0);

/// Lets it be this time now, or the real one.
pub fn pretend(at: Option<i64>) {
    SHIFT.store(0, Ordering::Relaxed);
    SHIFT.store(at.map_or(0, |at| (at - now()) * 1000), Ordering::Relaxed);
}

pub fn now() -> i64 {
    (now_ms() / 1000) as i64
}

pub fn now_ms() -> u128 {
    let real = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_millis());
    real.saturating_add_signed(SHIFT.load(Ordering::Relaxed).into())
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

/// Year, month and day of today.
pub fn today() -> (i32, u32, u32) {
    let (year, month, day) = civil((now() + OFFSET).div_euclid(DAY));
    (year as i32, month as u32, day as u32)
}

pub fn days_in(year: i32, month: u32) -> u32 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// `09:05:00`
pub fn clock(at: i64) -> String {
    duration((at + OFFSET).rem_euclid(DAY))
}

/// The hour and the minute.
pub fn minute(at: i64) -> String {
    let mut clock = clock(at);
    clock.truncate("00:00".len());
    clock
}

pub fn date_and_clock(at: i64) -> String {
    format!("{} {}", date(at), clock(at))
}

/// `2026/12/27`, as `toLocaleDateString()` gives it in Taiwan.
pub fn local_date(at: i64) -> String {
    let (year, month, day) = civil((at + OFFSET).div_euclid(DAY));
    format!("{year}/{month}/{day}")
}

/// `2026/12/27 下午3:05:00`, as `toLocaleString()` gives it in Taiwan.
pub fn local(at: i64) -> String {
    let seconds = (at + OFFSET).rem_euclid(DAY);
    let hour = seconds / 3600;
    let half = if hour < 12 { "上午" } else { "下午" };
    format!("{} {half}{}:{:02}:{:02}", local_date(at), (hour + 11) % 12 + 1, seconds / 60 % 60, seconds % 60)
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
        assert_eq!(local(951_782_400), "2000/2/29 上午8:00:00");
        assert_eq!(local(1_798_300_800), "2026/12/27 上午12:00:00");
    }

    #[test]
    fn february_has_a_leap_day() {
        assert_eq!([1900, 2000, 2024, 2026].map(|year| days_in(year, 2)), [28, 29, 29, 28]);
    }

    #[test]
    fn lengths_have_two_digits() {
        assert_eq!(duration(3725), "01:02:05");
    }
}
