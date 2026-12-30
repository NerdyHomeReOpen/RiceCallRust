//! Dates as the App writes them. Times are seconds since 1970.

use std::{
    sync::{
        LazyLock,
        atomic::{AtomicI64, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};

use crate::i18n::{t, tf};

const DAY: i64 = 86400;
/// Pictures and tests are the same everywhere.
const TAIWAN: i64 = 8 * 3600;

/// Milliseconds between the clock of the computer and the one that is shown, for pictures of a certain day.
static SHIFT: AtomicI64 = AtomicI64::new(0);

/// Lets it be this time now, or the real one.
pub fn pretend(at: Option<i64>) {
    SHIFT.store(0, Ordering::Relaxed);
    SHIFT.store(at.map_or(0, |at| (at - now()) * 1000), Ordering::Relaxed);
}

fn is_pretended() -> bool {
    cfg!(test) || SHIFT.load(Ordering::Relaxed) != 0
}

/// How many seconds the clock of this computer is ahead of UTC at a time.
fn offset(at: i64) -> i64 {
    if is_pretended() { TAIWAN } else { system::offset(at).unwrap_or(TAIWAN) }
}

#[cfg(unix)]
mod system {
    use std::ffi::{c_char, c_int, c_long};

    /// `struct tm` of macOS and Linux.
    #[repr(C)]
    struct Parts {
        numbers: [c_int; 9],
        offset: c_long,
        zone: *const c_char,
    }

    unsafe extern "C" {
        fn localtime_r(time: *const i64, parts: *mut Parts) -> *mut Parts;
    }

    pub fn offset(at: i64) -> Option<i64> {
        let mut parts = Parts { numbers: [0; 9], offset: 0, zone: std::ptr::null() };
        // SAFETY: both pointers are valid during the call, and `Parts` is as large as what is written there.
        let result = unsafe { localtime_r(&raw const at, &raw mut parts) };
        (!result.is_null()).then_some(parts.offset as i64)
    }
}

#[cfg(windows)]
mod system {
    use windows::Win32::{
        Foundation::{FILETIME, SYSTEMTIME},
        System::Time::{FileTimeToSystemTime, SystemTimeToFileTime, SystemTimeToTzSpecificLocalTimeEx},
    };

    /// Seconds from 1601, where the time of Windows begins, to 1970.
    const BEGIN: i64 = 11_644_473_600;
    const TICKS: i64 = 10_000_000;

    pub fn offset(at: i64) -> Option<i64> {
        let ticks = at.checked_add(BEGIN)?.checked_mul(TICKS)?;
        let file = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
        let (mut utc, mut local, mut result) = (SYSTEMTIME::default(), SYSTEMTIME::default(), FILETIME::default());
        // SAFETY: all pointers are to values that live during the calls.
        unsafe {
            FileTimeToSystemTime(&raw const file, &raw mut utc).ok()?;
            SystemTimeToTzSpecificLocalTimeEx(None, &raw const utc, &raw mut local).ok()?;
            SystemTimeToFileTime(&raw const local, &raw mut result).ok()?;
        }
        Some(((i64::from(result.dwHighDateTime) << 32 | i64::from(result.dwLowDateTime)) - ticks) / TICKS)
    }
}

/// How a region writes days and times, as browsers do.
#[derive(Clone, Copy)]
struct Habit {
    order: Order,
    sign: char,
    /// Days and months have two digits.
    is_even: bool,
    /// Hours have two digits.
    has_even_hours: bool,
    /// The words for the halves of the day, and whether they stand before the hour.
    halves: Option<([&'static str; 2], bool)>,
    /// Between the day and the time.
    joint: &'static str,
}

#[derive(Clone, Copy)]
enum Order {
    YearFirst,
    DayFirst,
    MonthFirst,
}

impl Habit {
    /// `tag` is the language of the system. What a browser does not know is written as in the United States.
    fn of(tag: &str) -> Self {
        let tag = tag.replace('_', "-");
        let language = tag.split('-').next().unwrap_or_default();
        let has = |name: &str| tag.split('-').skip(1).any(|part| part.eq_ignore_ascii_case(name));
        let habit = |order, sign, is_even, halves: Option<_>, joint| Self { order, sign, is_even, has_even_hours: halves.is_none() && !["ja", "es"].contains(&language), halves, joint };
        const CHINESE: Option<([&str; 2], bool)> = Some((["上午", "下午"], true));
        match language {
            "zh" if has("HK") || has("MO") => habit(Order::DayFirst, '/', false, CHINESE, " "),
            "zh" if has("TW") || has("Hant") => habit(Order::YearFirst, '/', false, CHINESE, " "),
            "zh" => habit(Order::YearFirst, '/', false, None, " "),
            "ja" => habit(Order::YearFirst, '/', false, None, " "),
            "es" => habit(Order::DayFirst, '/', false, None, ", "),
            "pt" => habit(Order::DayFirst, '/', true, None, ", "),
            "en" if has("GB") => habit(Order::DayFirst, '/', true, None, ", "),
            "ru" => habit(Order::DayFirst, '.', true, None, ", "),
            "tr" => habit(Order::DayFirst, '.', true, None, " "),
            _ => habit(Order::MonthFirst, '/', false, Some((["AM", "PM"], false)), ", "),
        }
    }

    fn of_system() -> Self {
        static HABIT: LazyLock<Habit> = LazyLock::new(|| Habit::of(&sys_locale::get_locale().unwrap_or_default()));
        if is_pretended() { Self::of("zh-TW") } else { *HABIT }
    }

    fn day(self, (year, month, day): (i64, i64, i64)) -> String {
        let [month, day] = [month, day].map(|number| if self.is_even { format!("{number:02}") } else { number.to_string() });
        let sign = self.sign;
        match self.order {
            Order::YearFirst => format!("{year}{sign}{month}{sign}{day}"),
            Order::DayFirst => format!("{day}{sign}{month}{sign}{year}"),
            Order::MonthFirst => format!("{month}{sign}{day}{sign}{year}"),
        }
    }

    /// `seconds` since midnight.
    fn time(self, seconds: i64) -> String {
        let hour = seconds / 3600;
        let rest = format!("{:02}:{:02}", seconds / 60 % 60, seconds % 60);
        match self.halves {
            Some((words, is_before)) => {
                let (word, hour) = (words[usize::from(hour >= 12)], (hour + 11) % 12 + 1);
                if is_before { format!("{word}{hour}:{rest}") } else { format!("{hour}:{rest} {word}") }
            }
            None if self.has_even_hours => format!("{hour:02}:{rest}"),
            None => format!("{hour}:{rest}"),
        }
    }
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
    let (year, month, day) = civil((at + offset(at)).div_euclid(DAY));
    format!("{year}-{month:02}-{day:02}")
}

/// Year, month and day of today.
pub fn today() -> (i32, u32, u32) {
    let (year, month, day) = civil((now() + offset(now())).div_euclid(DAY));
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
    duration((at + offset(at)).rem_euclid(DAY))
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

/// The time in UTC as the App writes it in the name of a recording, for example `2026-12-27T03-05-00-120Z`.
pub fn file_name(ms: u128) -> String {
    let at = (ms / 1000) as i64;
    let (year, month, day) = civil(at.div_euclid(DAY));
    format!("{year}-{month:02}-{day:02}T{}-{:03}Z", duration(at.rem_euclid(DAY)).replace(':', "-"), ms % 1000)
}

/// The day as `toLocaleDateString()` gives it: `2026/12/27` in Taiwan.
pub fn local_date(at: i64) -> String {
    Habit::of_system().day(civil((at + offset(at)).div_euclid(DAY)))
}

/// The time as `toLocaleTimeString()` gives it: `下午3:05:00` in Taiwan.
pub fn local_clock(at: i64) -> String {
    Habit::of_system().time((at + offset(at)).rem_euclid(DAY))
}

/// Both, as `toLocaleString()` gives them.
pub fn local(at: i64) -> String {
    format!("{}{}{}", local_date(at), Habit::of_system().joint, local_clock(at))
}

/// Hours, minutes and seconds of a length of time.
pub fn duration(seconds: i64) -> String {
    format!("{:02}:{:02}:{:02}", seconds / 3600, seconds / 60 % 60, seconds % 60)
}

/// Time of a message: only the clock today, with the day before that.
pub fn stamp(at: i64) -> String {
    let day = |at: i64| (at + offset(at)).div_euclid(DAY);
    match day(now()) - day(at) {
        0 => clock(at),
        1 => format!("{} {}", t("yesterday"), clock(at)),
        _ => format!("{} {}", local_date(at), clock(at)),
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
    fn a_recording_is_named_after_its_time() {
        assert_eq!(file_name(1_798_300_800_120), "2026-12-26T16-00-00-120Z");
    }

    #[test]
    fn regions_write_days_and_times_in_their_own_way() {
        let write = |tag: &str| {
            let habit = Habit::of(tag);
            format!("{}{}{}", habit.day((2026, 3, 7)), habit.joint, habit.time(9 * 3600 + 5 * 60))
        };
        // What browsers give for `new Date(2026, 2, 7, 9, 5).toLocaleString(tag)`.
        for (tag, text) in [
            ("zh-TW", "2026/3/7 上午9:05:00"),
            ("zh-Hant-TW", "2026/3/7 上午9:05:00"),
            ("zh-HK", "7/3/2026 上午9:05:00"),
            ("zh-CN", "2026/3/7 09:05:00"),
            ("ja-JP", "2026/3/7 9:05:00"),
            ("en-US", "3/7/2026, 9:05:00 AM"),
            ("en-GB", "07/03/2026, 09:05:00"),
            ("es-ES", "7/3/2026, 9:05:00"),
            ("pt-BR", "07/03/2026, 09:05:00"),
            ("ru-RU", "07.03.2026, 09:05:00"),
            ("tr-TR", "07.03.2026 09:05:00"),
        ] {
            assert_eq!(write(tag), text, "{tag}");
        }
        assert_eq!(Habit::of("en-US").time(0), "12:00:00 AM");
        assert_eq!(Habit::of("zh-TW").time(12 * 3600), "下午12:00:00");
    }

    /// The clock of the computer that runs the test may be anywhere.
    #[test]
    fn the_system_knows_its_offset() {
        let offset = system::offset(1_798_300_800).unwrap();
        assert!(offset.abs() <= 14 * 3600 && offset % 900 == 0, "{offset}");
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
