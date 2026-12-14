//! World clocks: the time zones (from the time zone database bundled with `jiff`, so every phone has the same
//! ones), city names, "Today · 1 h behind", and Compare times. 0.20.4's `Zones` in `Alarms.kt`.

use jiff::tz::TimeZone;
use jiff::Timestamp;

use crate::format::{hours_text, time_text};
use crate::words::{fill, w};

/// A time zone by its IANA name, if the bundled database has it.
pub fn zone(name: &str) -> Option<TimeZone> {
    if name.is_empty() || name.len() > 200 {
        return None;
    }
    jiff::tz::db().get(name).ok()
}

/// A time zone the database knows (one from a newer phone, a backup or a typo might not be).
pub fn zone_known(name: &str) -> bool {
    zone(name).is_some()
}

/// The city in a zone's name: "Australia/Lord_Howe" is "Lord Howe".
pub fn city_name(zone: &str) -> String {
    zone.rsplit('/').next().unwrap_or(zone).replace('_', " ")
}

/// A city to add: its time zone and its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    /// The IANA zone.
    pub zone: String,
    /// The city's name.
    pub name: String,
}

/// Every place with its own time zone, by city name (0.20.4's list: names with a `/`, not `Etc/` or `SystemV/`,
/// starting with a capital).
pub fn all_places() -> Vec<Place> {
    let mut out: Vec<Place> = jiff::tz::db()
        .available()
        .map(|n| n.as_str().to_string())
        .filter(|z| {
            z.contains('/')
                && [
                    "Africa/",
                    "America/",
                    "Antarctica/",
                    "Asia/",
                    "Atlantic/",
                    "Australia/",
                    "Europe/",
                    "Indian/",
                    "Pacific/",
                ]
                .iter()
                .any(|p| z.starts_with(p))
                && z.chars().next().is_some_and(char::is_uppercase)
        })
        .map(|z| Place {
            name: city_name(&z),
            zone: z,
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.zone.cmp(&b.zone)));
    out
}

/// The places whose city or zone holds `query` (any case; spaces and underscores alike). All of them for "".
pub fn search(query: &str) -> Vec<Place> {
    let q = query.trim().to_lowercase().replace('_', " ");
    all_places()
        .into_iter()
        .filter(|p| {
            q.is_empty()
                || p.name.to_lowercase().contains(&q)
                || p.zone.to_lowercase().replace('_', " ").contains(&q)
        })
        .collect()
}

/// The difference in minutes between `there` and `here` at `now` (positive: ahead).
pub fn offset_minutes(here: &TimeZone, there: &TimeZone, now: Timestamp) -> i32 {
    (there.to_offset(now).seconds() - here.to_offset(now).seconds()) / 60
}

/// "1 h ahead", "10 h behind", "5 h 30 min ahead" or "Same time", against `here`.
pub fn offset_text(here: &TimeZone, there: &TimeZone, now: Timestamp) -> String {
    let diff = offset_minutes(here, there, now);
    if diff == 0 {
        return w("clk_same_time");
    }
    let amount = hours_text(i64::from(diff.abs()));
    fill(
        if diff > 0 { "clk_ahead" } else { "clk_behind" },
        &[&amount],
    )
}

/// "Today", "Tomorrow" or "Yesterday" there, compared with here.
pub fn day_text(here: &TimeZone, there: &TimeZone, now: Timestamp) -> String {
    let h = now.to_zoned(here.clone()).date();
    let t = now.to_zoned(there.clone()).date();
    w(if t > h {
        "clk_tomorrow"
    } else if t < h {
        "clk_yesterday"
    } else {
        "clk_today"
    })
}

/// A city card's line: "Today · 1 h behind", "Yesterday · 18 h behind".
pub fn city_line(here: &TimeZone, there: &TimeZone, now: Timestamp) -> String {
    format!(
        "{} · {}",
        day_text(here, there, now),
        offset_text(here, there, now)
    )
}

/// The time in a zone ("6:30 pm").
pub fn time_in(tz: &TimeZone, at: Timestamp, h24: bool) -> String {
    let z = at.to_zoned(tz.clone());
    time_text(z.hour(), z.minute(), h24)
}

/// Compare times: the slider runs a day either way in 15-minute steps.
pub const COMPARE_STEP: i32 = 15;
/// The furthest Compare times goes, either way (minutes).
pub const COMPARE_MAX: i32 = 24 * 60;

/// The minutes from now for a slider position (`0..=192`, 96 being now).
pub fn compare_offset(position: i32) -> i32 {
    ((position.clamp(0, 192)) - 96) * COMPARE_STEP
}

/// The Compare times card's words: the hint at now, else "+3 h from now · 1:30 pm here".
pub fn compare_words(offset_minutes: i32, here: &TimeZone, now: Timestamp, h24: bool) -> String {
    let offset = offset_minutes.clamp(-COMPARE_MAX, COMPARE_MAX);
    if offset == 0 {
        return w("clk_compare_hint");
    }
    let at = now
        .checked_add(jiff::SignedDuration::from_mins(i64::from(offset)))
        .unwrap_or(now);
    let sign = if offset > 0 { "+" } else { "\u{2212}" };
    fill(
        "clk_compare_at",
        &[
            &format!("{sign}{}", hours_text(i64::from(offset.abs()))),
            &time_in(here, at, h24),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tz(n: &str) -> TimeZone {
        zone(n).unwrap_or(TimeZone::UTC)
    }

    fn ts(s: &str) -> Timestamp {
        s.parse().unwrap_or(Timestamp::UNIX_EPOCH)
    }

    #[test]
    fn zones_and_names() {
        assert!(zone_known("Australia/Brisbane"));
        assert!(zone_known("America/Argentina/Buenos_Aires"));
        assert!(!zone_known("Mars/Olympus"));
        assert!(!zone_known(""));
        assert_eq!(city_name("Australia/Brisbane"), "Brisbane");
        assert_eq!(city_name("America/Argentina/Buenos_Aires"), "Buenos Aires");
        assert_eq!(city_name("UTC"), "UTC");
    }

    #[test]
    fn the_list_of_cities() {
        let all = all_places();
        assert!(all.len() > 300);
        assert!(all
            .iter()
            .all(|p| !p.zone.starts_with("Etc/") && p.zone.contains('/')));
        assert!(all
            .windows(2)
            .all(|w| w.first().map(|a| &a.name) <= w.get(1).map(|b| &b.name)));
        let found = search("lord how");
        assert!(found.iter().any(|p| p.zone == "Australia/Lord_Howe"));
        assert!(search("buenos_aires")
            .iter()
            .any(|p| p.name == "Buenos Aires"));
        assert!(search("Brisbane")
            .iter()
            .all(|p| p.name.contains("Brisbane")));
        assert_eq!(search("").len(), all.len());
        assert!(search("zzzz").is_empty());
    }

    #[test]
    fn offset_words() {
        let now = ts("2026-12-14T00:00:00Z");
        let syd = tz("Australia/Sydney");
        assert_eq!(
            offset_text(&syd, &tz("Australia/Brisbane"), now),
            "1 h behind"
        );
        assert_eq!(
            offset_text(&syd, &tz("Australia/Adelaide"), now),
            "0 h 30 min behind"
        );
        assert_eq!(
            offset_text(&tz("Australia/Brisbane"), &syd, now),
            "1 h ahead"
        );
        assert_eq!(
            offset_text(&syd, &tz("Asia/Kolkata"), now),
            "5 h 30 min behind"
        );
        assert_eq!(offset_text(&syd, &syd, now), "Same time");
        // 11 am Monday in Sydney is 5 pm Sunday in Los Angeles
        assert_eq!(
            city_line(&syd, &tz("America/Los_Angeles"), now),
            "Yesterday · 19 h behind"
        );
        assert_eq!(
            city_line(&syd, &tz("Australia/Brisbane"), now),
            "Today · 1 h behind"
        );
        assert_eq!(day_text(&tz("America/New_York"), &syd, now), "Tomorrow");
    }

    #[test]
    fn compare_times() {
        let now = ts("2026-12-14T00:00:00Z");
        let bne = tz("Australia/Brisbane");
        assert_eq!(
            compare_words(0, &bne, now, false),
            "Slide to see any time here in every city."
        );
        assert_eq!(
            compare_words(180, &bne, now, false),
            "+3 h from now · 1:00 pm here"
        );
        assert_eq!(
            compare_words(-90, &bne, now, true),
            "\u{2212}1 h 30 min from now · 8:30 here"
        );
        assert_eq!(compare_offset(96), 0);
        assert_eq!(compare_offset(0), -1440);
        assert_eq!(compare_offset(500), 1440);
    }
}
