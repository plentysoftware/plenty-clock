//! The stopwatch (0.20.4's `Stopwatch` and the Stopwatch tab): it's only a start time, so it keeps going with the
//! app closed; laps with their splits, the fastest and slowest; saved times as words and as a .csv file.

use jiff::tz::TimeZone;
use jiff::Timestamp;

use crate::format::{day_number, day_short, month_short, stopwatch as fmt, time_text};
use crate::record::SavedTime;
use crate::words::{fill, w};

/// The stopwatch's state (0.20.4's `plenty_clock_stopwatch`): times are the phone's clock since it started
/// (`elapsedRealtime`), so changing the time of day doesn't move it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Stopwatch {
    /// When it was started (0: stopped).
    pub started: i64,
    /// Time from before the last pause.
    pub before: i64,
    /// The time at each lap, from the start.
    pub laps: Vec<i64>,
}

impl Stopwatch {
    /// Running.
    pub fn running(&self) -> bool {
        self.started != 0
    }

    /// The time so far at `now`.
    pub fn elapsed(&self, now: i64) -> i64 {
        self.before
            + if self.running() {
                (now - self.started).max(0)
            } else {
                0
            }
    }

    /// Start (or carry on).
    pub fn start(&mut self, now: i64) {
        if !self.running() {
            self.started = now.max(1);
        }
    }

    /// Pause.
    pub fn pause(&mut self, now: i64) {
        if self.running() {
            self.before = self.elapsed(now);
            self.started = 0;
        }
    }

    /// A lap (only while running).
    pub fn lap(&mut self, now: i64) {
        if self.running() && self.laps.len() < crate::record::MAX_LAPS {
            let e = self.elapsed(now);
            self.laps.push(e);
        }
    }

    /// Back to nothing.
    pub fn reset(&mut self) {
        *self = Stopwatch::default();
    }

    /// Saves it with a name (blank: the suggested one), up to 60 characters.
    pub fn save(&self, name: &str, suggested: &str, now: i64, saved_at_ms: i64) -> SavedTime {
        let n = name.trim();
        SavedTime {
            name: crate::json::take(if n.is_empty() { suggested } else { n }, 60),
            total: self.elapsed(now),
            laps: self.laps.clone(),
            at: saved_at_ms,
            extra: serde_json::Map::new(),
        }
    }
}

/// Each lap's own time: the time at the lap less the time at the one before.
pub fn splits(laps: &[i64]) -> Vec<i64> {
    let mut prev = 0;
    laps.iter()
        .map(|t| {
            let s = t - prev;
            prev = *t;
            s
        })
        .collect()
}

/// A lap's mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    /// Nothing special.
    None,
    /// The fastest (with a flag and "Fastest").
    Fastest,
    /// The slowest ("Slowest").
    Slowest,
}

/// The fewest laps for marking the fastest and slowest.
pub const MARK_FROM_LAPS: usize = 3;

/// Each lap's mark: with 3 laps or more, the fastest and the slowest (the first of each if there are ties).
pub fn marks(laps: &[i64]) -> Vec<Mark> {
    let s = splits(laps);
    let mut out = vec![Mark::None; s.len()];
    if s.len() < MARK_FROM_LAPS {
        return out;
    }
    let fastest = s
        .iter()
        .enumerate()
        .min_by_key(|(_, v)| **v)
        .map(|(i, _)| i);
    let slowest = s
        .iter()
        .enumerate()
        .max_by_key(|(i, v)| (**v, std::cmp::Reverse(*i)))
        .map(|(i, _)| i);
    if let (Some(f), Some(sl)) = (fastest, slowest) {
        if f != sl {
            if let Some(m) = out.get_mut(f) {
                *m = Mark::Fastest;
            }
            if let Some(m) = out.get_mut(sl) {
                *m = Mark::Slowest;
            }
        }
    }
    out
}

/// A mark's word ("Fastest", "Slowest", or "").
pub fn mark_words(m: Mark) -> String {
    match m {
        Mark::None => String::new(),
        Mark::Fastest => w("clk_fastest"),
        Mark::Slowest => w("clk_slowest"),
    }
}

/// A lap row: ("Lap 3", "+1:02.35", "3:10.00").
pub fn lap_row(laps: &[i64], i: usize) -> Option<(String, String, String)> {
    let at = *laps.get(i)?;
    let split = *splits(laps).get(i)?;
    Some((
        fill("clk_lap_n", &[&(i + 1).to_string()]),
        format!("+{}", fmt(split)),
        fmt(at),
    ))
}

/// When a time was saved: "Mon 7 Dec, 6:30 am".
pub fn saved_date(at_ms: i64, tz: &TimeZone, h24: bool) -> String {
    let z = Timestamp::from_millisecond(at_ms)
        .unwrap_or(Timestamp::UNIX_EPOCH)
        .to_zoned(tz.clone());
    format!(
        "{} {} {}, {}",
        day_short(day_number(z.date())),
        z.day(),
        month_short(z.month()),
        time_text(z.hour(), z.minute(), h24)
    )
}

/// The suggested name: "Stopwatch 14 Dec".
pub fn default_name(now_ms: i64, tz: &TimeZone) -> String {
    let z = Timestamp::from_millisecond(now_ms)
        .unwrap_or(Timestamp::UNIX_EPOCH)
        .to_zoned(tz.clone());
    fill(
        "clk_saved_default_name",
        &[&format!("{} {}", z.day(), month_short(z.month()))],
    )
}

/// A saved time's second line: "Mon 7 Dec, 6:30 am · 3 laps".
pub fn saved_line(t: &SavedTime, tz: &TimeZone, h24: bool) -> String {
    let mut s = saved_date(t.at, tz, h24);
    if !t.laps.is_empty() {
        s.push_str(" · ");
        s.push_str(&crate::words::count("clk_laps", t.laps.len() as i64));
    }
    s
}

/// A saved time as words, to share: its name, when, "Total 3:10.00", then each lap ("Lap 1: +1:02.35  (1:02.35)").
pub fn saved_words(t: &SavedTime, tz: &TimeZone, h24: bool) -> String {
    let mut s = format!("{}\n{}\n", t.name, saved_date(t.at, tz, h24));
    s.push_str(&fill("clk_total_time", &[&fmt(t.total)]));
    s.push('\n');
    for (i, (at, split)) in t.laps.iter().zip(splits(&t.laps)).enumerate() {
        s.push_str(&format!(
            "{}: +{}  ({})\n",
            fill("clk_lap_n", &[&(i + 1).to_string()]),
            fmt(split),
            fmt(*at)
        ));
    }
    s.trim().to_string()
}

/// A saved time as a .csv file, as 0.20.4 wrote it: `lap,split,time`, a row each lap, then `total,,` and the total.
pub fn saved_csv(t: &SavedTime) -> String {
    let mut s = String::from("lap,split,time\n");
    for (i, (at, split)) in t.laps.iter().zip(splits(&t.laps)).enumerate() {
        s.push_str(&format!("{},{},{}\n", i + 1, fmt(split), fmt(*at)));
    }
    s.push_str(&format!("total,,{}\n", fmt(t.total)));
    s
}

/// The .csv file's name: the saved time's name with only letters, digits, spaces, `_`, `.` and `-` ("stopwatch"
/// if nothing's left).
pub fn csv_file_name(t: &SavedTime) -> String {
    let n: String = t
        .name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '_' | '.' | '-'))
        .collect();
    if n.trim().is_empty() {
        "stopwatch.csv".to_string()
    } else {
        format!("{n}.csv")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bne() -> TimeZone {
        crate::world::zone("Australia/Brisbane").unwrap_or(TimeZone::UTC)
    }

    fn run() -> SavedTime {
        SavedTime {
            name: "Morning run".into(),
            total: 190_000,
            laps: vec![62_350, 125_000, 190_000],
            // Monday 7 December 2026, 6:30 am in Brisbane
            at: 1_796_589_000_000,
            extra: serde_json::Map::new(),
        }
    }

    #[test]
    fn running_pausing_and_laps() {
        let mut s = Stopwatch::default();
        s.lap(5);
        assert!(s.laps.is_empty());
        s.start(1_000);
        assert_eq!(s.elapsed(3_000), 2_000);
        s.lap(3_000);
        s.pause(4_000);
        assert_eq!(s.elapsed(99_999), 3_000);
        s.lap(5_000);
        assert_eq!(s.laps, vec![2_000]);
        s.start(10_000);
        s.start(11_000);
        assert_eq!(s.elapsed(12_000), 5_000);
        let saved = s.save("  ", "Stopwatch 7 Dec", 12_000, 77);
        assert_eq!(
            (saved.name.as_str(), saved.total, saved.at),
            ("Stopwatch 7 Dec", 5_000, 77)
        );
        assert_eq!(s.save(&"x".repeat(80), "", 12_000, 0).name.len(), 60);
        s.reset();
        assert_eq!(s, Stopwatch::default());
    }

    #[test]
    fn fastest_and_slowest_from_three_laps() {
        assert_eq!(splits(&[10, 25, 30]), vec![10, 15, 5]);
        assert_eq!(
            marks(&[10, 25, 30]),
            vec![Mark::None, Mark::Slowest, Mark::Fastest]
        );
        assert_eq!(marks(&[10, 25]), vec![Mark::None, Mark::None]);
        assert_eq!(marks(&[10, 20, 30]), vec![Mark::None; 3]);
        assert_eq!(
            marks(&[10, 15, 25, 30]),
            vec![Mark::Slowest, Mark::Fastest, Mark::None, Mark::None]
        );
        assert!(marks(&[]).is_empty());
        assert_eq!(mark_words(Mark::Fastest), "Fastest");
        assert_eq!(mark_words(Mark::Slowest), "Slowest");
        assert_eq!(
            lap_row(&[62_350, 125_000], 1),
            Some(("Lap 2".into(), "+1:02.65".into(), "2:05.00".into()))
        );
        assert_eq!(lap_row(&[], 0), None);
    }

    #[test]
    fn saved_times_as_words() {
        let t = run();
        assert_eq!(saved_date(t.at, &bne(), false), "Mon 7 Dec, 6:30 am");
        assert_eq!(saved_line(&t, &bne(), false), "Mon 7 Dec, 6:30 am · 3 laps");
        assert_eq!(
            saved_words(&t, &bne(), false),
            "Morning run\nMon 7 Dec, 6:30 am\nTotal 3:10.00\nLap 1: +1:02.35  (1:02.35)\n\
             Lap 2: +1:02.65  (2:05.00)\nLap 3: +1:05.00  (3:10.00)"
        );
        assert_eq!(default_name(t.at, &bne()), "Stopwatch 7 Dec");
    }

    #[test]
    fn saved_times_as_csv() {
        assert_eq!(
            saved_csv(&run()),
            "lap,split,time\n1,1:02.35,1:02.35\n2,1:02.65,2:05.00\n3,1:05.00,3:10.00\ntotal,,3:10.00\n"
        );
        let mut none = run();
        none.laps.clear();
        assert_eq!(saved_csv(&none), "lap,split,time\ntotal,,3:10.00\n");
        assert_eq!(csv_file_name(&run()), "Morning run.csv");
        none.name = "5 km / park!".into();
        assert_eq!(csv_file_name(&none), "5 km  park.csv");
        none.name = "☀️".into();
        assert_eq!(csv_file_name(&none), "stopwatch.csv");
    }
}
