//! Times and lengths of time in words, as 0.20.4 shows them (`MainActivity.timeText`, `Sleep.hoursText`,
//! `Alarms.untilText`, `Stopwatch.format`). English only, like every Plenty app.

use crate::words::{fill, w};

/// Day names, Monday (1) first, as Clock numbers days.
const DAYS_SHORT: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const DAYS_FULL: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];
const MONTHS_SHORT: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
const MONTHS_FULL: [&str; 12] = [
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

/// "Mon" for 1 ... "Sun" for 7 ("" for anything else).
pub fn day_short(day: i8) -> &'static str {
    usize::try_from(day - 1)
        .ok()
        .and_then(|i| DAYS_SHORT.get(i))
        .copied()
        .unwrap_or_default()
}

/// "Monday" for 1 ... "Sunday" for 7.
pub fn day_full(day: i8) -> &'static str {
    usize::try_from(day - 1)
        .ok()
        .and_then(|i| DAYS_FULL.get(i))
        .copied()
        .unwrap_or_default()
}

/// "Jan" for 1 ... "Dec" for 12.
pub fn month_short(month: i8) -> &'static str {
    usize::try_from(month - 1)
        .ok()
        .and_then(|i| MONTHS_SHORT.get(i))
        .copied()
        .unwrap_or_default()
}

/// "January" for 1 ... "December" for 12.
pub fn month_full(month: i8) -> &'static str {
    usize::try_from(month - 1)
        .ok()
        .and_then(|i| MONTHS_FULL.get(i))
        .copied()
        .unwrap_or_default()
}

/// Clock's day number (1 Monday ... 7 Sunday) of a date.
pub fn day_number(d: jiff::civil::Date) -> i8 {
    d.weekday().to_monday_one_offset()
}

/// "6:00 am" or "18:00" (Settings › Format's 12 or 24-hour clock).
pub fn time_text(hour: i8, minute: i8, h24: bool) -> String {
    if h24 {
        return format!("{hour}:{minute:02}");
    }
    let h = if hour % 12 == 0 { 12 } else { hour % 12 };
    let ap = if hour < 12 { w("clk_am") } else { w("clk_pm") };
    format!("{h}:{minute:02} {ap}")
}

/// "8 h" or "7 h 30 min".
pub fn hours_text(minutes: i64) -> String {
    let (h, m) = (minutes / 60, minutes % 60);
    if m == 0 {
        fill("clk_hours", &[&h.to_string()])
    } else {
        fill("clk_hours_minutes", &[&h.to_string(), &m.to_string()])
    }
}

/// "in 7 h 30 min", "in 2 d 3 h", "in 5 min" until `at_ms` (rounded up to the minute).
pub fn until_text(at_ms: i64, now_ms: i64) -> String {
    let mins = (at_ms.saturating_sub(now_ms).saturating_add(59_999) / 60_000).max(0);
    let (d, h, m) = (mins / (24 * 60), (mins % (24 * 60)) / 60, mins % 60);
    if d > 0 {
        fill("clk_in_dh", &[&d.to_string(), &h.to_string()])
    } else if h > 0 {
        fill("clk_in_hm", &[&h.to_string(), &m.to_string()])
    } else {
        fill("clk_in_m", &[&m.to_string()])
    }
}

/// A stopwatch time: "1:02.35", or "1:02:03.4" past an hour.
pub fn stopwatch(ms: i64) -> String {
    let ms = ms.max(0);
    let h = ms / 3_600_000;
    let m = (ms / 60_000) % 60;
    let s = (ms / 1000) % 60;
    let cs = (ms / 10) % 100;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}.{}", cs / 10)
    } else {
        format!("{m}:{s:02}.{cs:02}")
    }
}

/// A countdown: "07:00", or "1:02:03" past an hour (whole seconds, rounded up).
pub fn hms(ms: i64) -> String {
    let total = (ms.max(0).saturating_add(999)) / 1000;
    let (h, m, s) = (total / 3600, (total / 60) % 60, total % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

/// A length in short words: "4 h", "1 h 30 min", "7 min", "45 s", "1:30".
pub fn hms_short(ms: i64) -> String {
    let total = (ms.max(0).saturating_add(999)) / 1000;
    let (h, m, s) = (total / 3600, (total / 60) % 60, total % 60);
    if h > 0 && m == 0 {
        fill("clk_h", &[&h.to_string()])
    } else if h > 0 {
        fill("clk_h_min", &[&h.to_string(), &m.to_string()])
    } else if s == 0 {
        fill("clk_min", &[&m.to_string()])
    } else if m == 0 {
        fill("clk_sec", &[&s.to_string()])
    } else {
        format!("{m}:{s:02}")
    }
}

/// "Tue 15 Dec".
pub fn short_date(d: jiff::civil::Date) -> String {
    format!(
        "{} {} {}",
        day_short(day_number(d)),
        d.day(),
        month_short(d.month())
    )
}

/// "Sat 19 Dec 2026".
pub fn short_date_year(d: jiff::civil::Date) -> String {
    format!("{} {}", short_date(d), d.year())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times() {
        assert_eq!(time_text(6, 0, false), "6:00 am");
        assert_eq!(time_text(0, 5, false), "12:05 am");
        assert_eq!(time_text(12, 0, false), "12:00 pm");
        assert_eq!(time_text(18, 30, false), "6:30 pm");
        assert_eq!(time_text(18, 30, true), "18:30");
        assert_eq!(time_text(6, 5, true), "6:05");
    }

    #[test]
    fn lengths() {
        assert_eq!(hours_text(480), "8 h");
        assert_eq!(hours_text(450), "7 h 30 min");
        assert_eq!(until_text(27_000_000, 0), "in 7 h 30 min");
        assert_eq!(until_text(1, 0), "in 1 min");
        assert_eq!(until_text(0, 0), "in 0 min");
        assert_eq!(until_text(-5, 0), "in 0 min");
        assert_eq!(until_text(2 * 86_400_000 + 3 * 3_600_000, 0), "in 2 d 3 h");
        assert_eq!(hms(420_000), "07:00");
        assert_eq!(hms(3_723_000), "1:02:03");
        assert_eq!(hms_short(4 * 3_600_000), "4 h");
        assert_eq!(hms_short(90 * 60_000), "1 h 30 min");
        assert_eq!(hms_short(7 * 60_000), "7 min");
        assert_eq!(hms_short(45_000), "45 s");
        assert_eq!(hms_short(90_000), "1:30");
    }

    #[test]
    fn stopwatch_as_0_20_4() {
        assert_eq!(stopwatch(62_350), "1:02.35");
        assert_eq!(stopwatch(3_723_400), "1:02:03.4");
        assert_eq!(stopwatch(0), "0:00.00");
    }

    #[test]
    fn dates() {
        let d = jiff::civil::date(2026, 12, 15);
        assert_eq!(short_date(d), "Tue 15 Dec");
        assert_eq!(
            short_date_year(jiff::civil::date(2026, 12, 19)),
            "Sat 19 Dec 2026"
        );
        assert_eq!(day_short(0), "");
        assert_eq!(day_full(7), "Sunday");
        assert_eq!(month_full(12), "December");
        assert_eq!(month_short(13), "");
    }
}
