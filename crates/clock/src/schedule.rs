//! When alarms ring (0.20.4's `Alarms.nextAt`), with `jiff` and its bundled time zone database: repeating days,
//! once, a set date, skip the next one, paused until a day, public holidays, groups turned off; and the notices
//! before a ring (the upcoming notice, the bedtime reminder, the early start for wake-up lights and weather).
//!
//! Times are ms since 1970 (as the records keep them). A time that doesn't exist on the day (2:30 am as the clocks
//! go forward) rings the same amount later, at 3:30 am, as Java's `atZone` did; a time that happens twice (as the
//! clocks go back) rings the first time.

use std::collections::BTreeSet;

use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::Timestamp;

use crate::format::{day_full, day_number, day_short, short_date_year, time_text, until_text};
use crate::record::{parse_date, Alarm};
use crate::words::{fill, w};

/// The longest it looks ahead for a ring (paused for months, a date far off, holidays in a row).
pub const AHEAD_DAYS: i64 = 400;

/// What else decides whether an alarm rings.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Rules {
    /// The ids of alarm groups turned off.
    pub off_groups: BTreeSet<String>,
    /// Every alarm paused until this day (they ring again from it).
    pub paused_until: Option<Date>,
    /// Public holidays (for alarms that skip them).
    pub holidays: BTreeSet<Date>,
}

impl Rules {
    /// The rules from what's kept: the groups that are off, Settings' `paused_until` (only while it's after
    /// `today`: a pause that's over is forgotten) and the holidays calendar's days.
    pub fn new(
        off_groups: BTreeSet<String>,
        paused_until: &str,
        holidays: BTreeSet<Date>,
        today: Date,
    ) -> Self {
        Rules {
            off_groups,
            paused_until: parse_date(paused_until).filter(|d| *d > today),
            holidays,
        }
    }
}

fn ms(t: Timestamp) -> i64 {
    t.as_millisecond()
}

fn from_ms(ms: i64) -> Timestamp {
    Timestamp::from_millisecond(ms).unwrap_or(if ms < 0 {
        Timestamp::MIN
    } else {
        Timestamp::MAX
    })
}

/// The moment `day` at `hour`:`minute` happens in `tz` (later by the gap if it doesn't exist; the first if twice).
pub fn moment(day: Date, hour: i8, minute: i8, tz: &TimeZone) -> Option<i64> {
    let dt = day.at(hour, minute, 0, 0);
    tz.to_ambiguous_zoned(dt)
        .compatible()
        .ok()
        .map(|z| ms(z.timestamp()))
}

/// The next time `a` rings after `now_ms`, in `tz`. `None` if it's off, its group is off, or it won't ring again
/// (a date gone by, or nothing in the next 400 days).
pub fn next_at(a: &Alarm, now_ms: i64, tz: &TimeZone, rules: &Rules) -> Option<i64> {
    if !a.on {
        return None;
    }
    if !a.group.is_empty() && rules.off_groups.contains(&a.group) {
        return None;
    }
    let mut from = now_ms.max(a.skip_until);
    if a.days.is_empty() {
        from = from.max(a.set_at);
    }
    let ok = |day: Date| {
        rules.paused_until.is_none_or(|p| day >= p)
            && !(a.holidays && !a.days.is_empty() && rules.holidays.contains(&day))
    };
    if !a.date.is_empty() {
        let day = parse_date(&a.date)?;
        let at = moment(day, a.hour, a.minute, tz)?;
        return (at > from && ok(day)).then_some(at);
    }
    let start = from_ms(from).to_zoned(tz.clone()).date();
    let mut day = start;
    for _ in 0..=AHEAD_DAYS {
        if (a.days.is_empty() || a.days.contains(&day_number(day))) && ok(day) {
            if let Some(at) = moment(day, a.hour, a.minute, tz) {
                if at > from {
                    return Some(at);
                }
            }
        }
        day = day.tomorrow().ok()?;
    }
    None
}

/// The alarm that rings next among `alarms`, and when.
pub fn next_of<'a>(
    alarms: &'a [Alarm],
    now_ms: i64,
    tz: &TimeZone,
    rules: &Rules,
) -> Option<(&'a Alarm, i64)> {
    alarms
        .iter()
        .filter_map(|a| next_at(a, now_ms, tz, rules).map(|at| (a, at)))
        .min_by_key(|(_, at)| *at)
}

/// "Tue 6:00 am".
pub fn day_and_time(at_ms: i64, tz: &TimeZone, h24: bool) -> String {
    let z = from_ms(at_ms).to_zoned(tz.clone());
    format!(
        "{} {}",
        day_short(day_number(z.date())),
        time_text(z.hour(), z.minute(), h24)
    )
}

/// The pinned line on the Alarms tab: "Next alarm in 7 h 30 min · Tue 6:00 am", or "No alarms on".
pub fn next_alarm_words(next_ms: Option<i64>, now_ms: i64, tz: &TimeZone, h24: bool) -> String {
    match next_ms {
        Some(at) => fill(
            "clk_next_alarm",
            &[&until_text(at, now_ms), &day_and_time(at, tz, h24)],
        ),
        None => w("clk_no_alarms_on"),
    }
}

/// What turning an alarm on says: "Rings in 7 h 30 min".
pub fn rings_in_words(at_ms: i64, now_ms: i64) -> String {
    fill("clk_rings_in", &[&until_text(at_ms, now_ms)])
}

/// An alarm's days in words: "Every day", "Weekdays", "Weekends", "Mon, Wed"; a one-off: "Today", "Tomorrow" or
/// the weekday it rings ("Once" if it won't); on a set date: "Sat 19 Dec 2026".
pub fn days_text(a: &Alarm, now_ms: i64, tz: &TimeZone) -> String {
    let d = &a.days;
    if d.is_empty() && !a.date.is_empty() {
        return parse_date(&a.date).map_or_else(|| w("clk_once"), short_date_year);
    }
    if d.is_empty() {
        let mut on = a.clone();
        on.on = true;
        let Some(at) = next_at(&on, now_ms, tz, &Rules::default()) else {
            return w("clk_once");
        };
        let today = from_ms(now_ms).to_zoned(tz.clone()).date();
        let day = from_ms(at).to_zoned(tz.clone()).date();
        return if day == today {
            w("clk_today")
        } else if Some(day) == today.tomorrow().ok() {
            w("clk_tomorrow")
        } else {
            day_full(day_number(day)).to_string()
        };
    }
    let all: BTreeSet<i8> = (1..=7).collect();
    let weekdays: BTreeSet<i8> = (1..=5).collect();
    let weekends: BTreeSet<i8> = [6, 7].into_iter().collect();
    if *d == all {
        w("clk_every_day")
    } else if *d == weekdays {
        w("clk_weekdays")
    } else if *d == weekends {
        w("clk_weekends")
    } else {
        d.iter()
            .map(|x| day_short(*x))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// When the upcoming notice comes: `upcoming` minutes (Settings) before the ring; none for 0.
pub fn upcoming_at(ring_ms: i64, upcoming_minutes: i64) -> Option<i64> {
    (upcoming_minutes > 0).then(|| ring_ms.saturating_sub(upcoming_minutes.saturating_mul(60_000)))
}

/// When a wake-up alarm's bedtime reminder comes: its sleep goal, then `bedtime_lead` minutes more, before the
/// ring. None for a standard alarm or one with the reminder off.
pub fn bedtime_reminder_at(a: &Alarm, ring_ms: i64, bedtime_lead: i64) -> Option<i64> {
    (a.is_wake() && a.bedtime)
        .then(|| ring_ms.saturating_sub((a.sleep_minutes + bedtime_lead).saturating_mul(60_000)))
}

/// When the early start comes: Home Assistant's wake-up lights `ha_lead` minutes before (1 to 120), else the
/// read-out's weather 20 minutes before; none if neither is wanted.
pub fn early_at(ring_ms: i64, lights: bool, ha_lead: i64, readout_weather: bool) -> Option<i64> {
    if lights {
        Some(ring_ms - ha_lead.clamp(1, 120) * 60_000)
    } else if readout_weather {
        Some(ring_ms - 20 * 60_000)
    } else {
        None
    }
}

/// "Turn off this time" on the upcoming notice: a one-off turns off; a repeating one skips just the ring at
/// `ring_ms`.
pub fn turn_off_this_time(a: &Alarm, ring_ms: i64) -> Alarm {
    let mut out = a.clone();
    if a.days.is_empty() {
        out.on = false;
        out.skip_until = 0;
    } else {
        out.skip_until = ring_ms;
    }
    out
}

/// After an alarm rings: a one-off turns itself off; any skip is over.
pub fn after_ring(a: &Alarm) -> Alarm {
    let mut out = a.clone();
    if a.days.is_empty() {
        out.on = false;
    }
    out.skip_until = 0;
    out
}

/// Skip the next one: no ring until just after the next one would have rung. `None` if it won't ring.
pub fn skip_next(a: &Alarm, now_ms: i64, tz: &TimeZone, rules: &Rules) -> Option<Alarm> {
    let at = next_at(a, now_ms, tz, rules)?;
    let mut out = a.clone();
    out.skip_until = at;
    Some(out)
}

/// A ring this long late isn't missed: Android hands it over in a moment.
pub const MISSED_GRACE_MS: i64 = 5 * 60_000;
/// A ring longer ago than this isn't news any more.
pub const MISSED_WINDOW_MS: i64 = 12 * 3_600_000;

/// Whether a ring set for `set_for_ms` was missed (the phone was off or restarting) and should be told.
pub fn is_missed(set_for_ms: i64, now_ms: i64) -> bool {
    set_for_ms > 0
        && set_for_ms <= now_ms - MISSED_GRACE_MS
        && set_for_ms >= now_ms - MISSED_WINDOW_MS
}

/// The missed-alarm words: "Work at 6:00 am didn't ring: the phone was off or restarting."
pub fn missed_words(a: &Alarm, at_ms: i64, tz: &TimeZone, h24: bool) -> String {
    let z = from_ms(at_ms).to_zoned(tz.clone());
    let name = if a.label.trim().is_empty() {
        w("clk_alarm")
    } else {
        a.label.clone()
    };
    fill(
        "clk_missed_text",
        &[&name, &time_text(z.hour(), z.minute(), h24)],
    )
}

/// "All alarms paused until 2 January. Tap to turn them back on."
pub fn paused_words(until: Date) -> String {
    fill(
        "clk_paused_until",
        &[&format!(
            "{} {}",
            until.day(),
            crate::format::month_full(until.month())
        )],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    fn tz(n: &str) -> TimeZone {
        crate::world::zone(n).unwrap_or(TimeZone::UTC)
    }

    /// ms for a wall-clock time in a zone (asserting it exists once).
    fn at(z: &str, y: i16, mo: i8, d: i8, h: i8, mi: i8) -> i64 {
        moment(date(y, mo, d), h, mi, &tz(z)).unwrap_or(0)
    }

    fn utc(s: &str) -> i64 {
        s.parse::<Timestamp>()
            .map(|t| t.as_millisecond())
            .unwrap_or(0)
    }

    fn alarm(h: i8, m: i8, days: &[i8]) -> Alarm {
        let mut a = Alarm::new(0);
        a.hour = h;
        a.minute = m;
        a.days = days.iter().copied().collect();
        a
    }

    const BNE: &str = "Australia/Brisbane";

    // 2026-12-07 is a Monday
    fn monday8am() -> i64 {
        at(BNE, 2026, 12, 7, 8, 0)
    }

    fn weekdays() -> Alarm {
        alarm(6, 30, &[1, 2, 3, 4, 5])
    }

    fn next(a: &Alarm, now: i64) -> Option<i64> {
        next_at(a, now, &tz(BNE), &Rules::default())
    }

    #[test]
    fn once_later_today_and_tomorrow_when_passed() {
        let mut a = alarm(9, 0, &[]);
        a.set_at = monday8am();
        assert_eq!(next(&a, monday8am()), Some(at(BNE, 2026, 12, 7, 9, 0)));
        let mut b = alarm(7, 0, &[]);
        b.set_at = monday8am();
        assert_eq!(next(&b, monday8am()), Some(at(BNE, 2026, 12, 8, 7, 0)));
        // a one-off set later than now rings after it was set
        let mut c = alarm(8, 30, &[]);
        c.set_at = at(BNE, 2026, 12, 7, 9, 0);
        assert_eq!(next(&c, monday8am()), Some(at(BNE, 2026, 12, 8, 8, 30)));
    }

    #[test]
    fn days_of_the_week() {
        assert_eq!(
            next(&weekdays(), monday8am()),
            Some(at(BNE, 2026, 12, 8, 6, 30))
        );
        // Friday 8 am: next is Monday
        assert_eq!(
            next(&weekdays(), at(BNE, 2026, 12, 11, 8, 0)),
            Some(at(BNE, 2026, 12, 14, 6, 30))
        );
        let weekends = alarm(9, 0, &[6, 7]);
        assert_eq!(
            next(&weekends, monday8am()),
            Some(at(BNE, 2026, 12, 12, 9, 0))
        );
        // later the same day
        assert_eq!(
            next(&alarm(20, 0, &[1]), monday8am()),
            Some(at(BNE, 2026, 12, 7, 20, 0))
        );
        // exactly now isn't next: a week on
        assert_eq!(
            next(&alarm(8, 0, &[1]), monday8am()),
            Some(at(BNE, 2026, 12, 14, 8, 0))
        );
    }

    #[test]
    fn off_never_rings() {
        let mut a = weekdays();
        a.on = false;
        assert_eq!(next(&a, monday8am()), None);
    }

    #[test]
    fn skipping_the_next_one() {
        let a = skip_next(&weekdays(), monday8am(), &tz(BNE), &Rules::default());
        assert_eq!(
            a.as_ref().map(|a| a.skip_until),
            Some(at(BNE, 2026, 12, 8, 6, 30))
        );
        assert_eq!(
            a.and_then(|a| next(&a, monday8am())),
            Some(at(BNE, 2026, 12, 9, 6, 30))
        );
        // turned off this time from the upcoming notice
        let ring = at(BNE, 2026, 12, 8, 6, 30);
        let skipped = turn_off_this_time(&weekdays(), ring);
        assert_eq!(
            next(&skipped, monday8am()),
            Some(at(BNE, 2026, 12, 9, 6, 30))
        );
        let mut once = alarm(9, 0, &[]);
        once.set_at = monday8am();
        assert!(!turn_off_this_time(&once, ring).on);
        // after it rings
        assert!(!after_ring(&once).on);
        let r = after_ring(&skipped);
        assert!(r.on);
        assert_eq!(r.skip_until, 0);
    }

    #[test]
    fn groups_turned_off() {
        let mut a = weekdays();
        a.group = "g1".into();
        let off = Rules {
            off_groups: ["g1".to_string()].into_iter().collect(),
            ..Rules::default()
        };
        assert_eq!(next_at(&a, monday8am(), &tz(BNE), &off), None);
        let other = Rules {
            off_groups: ["other".to_string()].into_iter().collect(),
            ..Rules::default()
        };
        assert_eq!(
            next_at(&a, monday8am(), &tz(BNE), &other),
            Some(at(BNE, 2026, 12, 8, 6, 30))
        );
    }

    #[test]
    fn paused_until_a_day() {
        let today = date(2026, 12, 7);
        let r = Rules::new(BTreeSet::new(), "2026-12-14", BTreeSet::new(), today);
        assert_eq!(
            next_at(&weekdays(), monday8am(), &tz(BNE), &r),
            Some(at(BNE, 2026, 12, 14, 6, 30))
        );
        // longer than a week: 27 January 2027 is a Wednesday
        let r = Rules::new(BTreeSet::new(), "2027-01-27", BTreeSet::new(), today);
        assert_eq!(
            next_at(&weekdays(), monday8am(), &tz(BNE), &r),
            Some(at(BNE, 2027, 1, 27, 6, 30))
        );
        // a pause that's over, or nonsense, is no pause
        assert_eq!(
            Rules::new(BTreeSet::new(), "2026-12-07", BTreeSet::new(), today).paused_until,
            None
        );
        assert_eq!(
            Rules::new(BTreeSet::new(), "soon", BTreeSet::new(), today).paused_until,
            None
        );
        assert_eq!(
            paused_words(date(2027, 1, 2)),
            "All alarms paused until 2 January. Tap to turn them back on."
        );
    }

    #[test]
    fn public_holidays() {
        let r = Rules {
            holidays: [date(2026, 12, 8), date(2026, 12, 9)].into_iter().collect(),
            ..Rules::default()
        };
        let mut skips = weekdays();
        skips.holidays = true;
        assert_eq!(
            next_at(&skips, monday8am(), &tz(BNE), &r),
            Some(at(BNE, 2026, 12, 10, 6, 30))
        );
        assert_eq!(
            next_at(&weekdays(), monday8am(), &tz(BNE), &r),
            Some(at(BNE, 2026, 12, 8, 6, 30))
        );
        // a one-off ignores holidays
        let mut once = alarm(9, 0, &[]);
        once.holidays = true;
        once.set_at = monday8am();
        let today = Rules {
            holidays: [date(2026, 12, 7)].into_iter().collect(),
            ..Rules::default()
        };
        assert_eq!(
            next_at(&once, monday8am(), &tz(BNE), &today),
            Some(at(BNE, 2026, 12, 7, 9, 0))
        );
        // every day a holiday for 400 days: never
        let all = Rules {
            holidays: (0..500)
                .filter_map(|i| {
                    date(2026, 12, 7)
                        .checked_add(jiff::Span::new().days(i))
                        .ok()
                })
                .collect(),
            ..Rules::default()
        };
        assert_eq!(next_at(&skips, monday8am(), &tz(BNE), &all), None);
    }

    #[test]
    fn on_a_set_date() {
        let mut a = alarm(5, 0, &[]);
        a.date = "2026-12-19".into();
        a.set_at = monday8am();
        assert_eq!(next(&a, monday8am()), Some(at(BNE, 2026, 12, 19, 5, 0)));
        assert_eq!(next(&a, at(BNE, 2026, 12, 19, 5, 1)), None);
        let paused = Rules::new(
            BTreeSet::new(),
            "2026-12-20",
            BTreeSet::new(),
            date(2026, 12, 7),
        );
        assert_eq!(next_at(&a, monday8am(), &tz(BNE), &paused), None);
        a.date = "2026-02-30".into();
        assert_eq!(next(&a, monday8am()), None);
    }

    #[test]
    fn sydney_clocks_go_back_in_april() {
        // 5 April 2026, 3 am AEDT becomes 2 am AEST
        let syd = tz("Australia/Sydney");
        let a = alarm(6, 0, &[7]);
        let now = utc("2026-04-03T00:00:00Z");
        let ring = next_at(&a, now, &syd, &Rules::default());
        assert_eq!(ring, Some(utc("2026-04-04T20:00:00Z")));
        // 2:30 am happens twice: the first
        let twice = alarm(2, 30, &[7]);
        assert_eq!(
            next_at(&twice, now, &syd, &Rules::default()),
            Some(utc("2026-04-04T15:30:00Z"))
        );
        // and the next day, 6 am is AEST
        let daily = alarm(6, 0, &[1, 2, 3, 4, 5, 6, 7]);
        let after = ring.unwrap_or(0);
        assert_eq!(
            next_at(&daily, after, &syd, &Rules::default()),
            Some(utc("2026-04-05T20:00:00Z"))
        );
    }

    #[test]
    fn sydney_clocks_go_forward_in_october() {
        // 4 October 2026, 2 am AEST becomes 3 am AEDT: 2:30 am doesn't exist, it rings at 3:30 am
        let syd = tz("Australia/Sydney");
        let now = utc("2026-10-02T00:00:00Z");
        let gap = alarm(2, 30, &[7]);
        let ring = next_at(&gap, now, &syd, &Rules::default());
        assert_eq!(ring, Some(utc("2026-10-03T16:30:00Z")));
        let z = from_ms(ring.unwrap_or(0)).to_zoned(syd.clone());
        assert_eq!((z.hour(), z.minute()), (3, 30));
        // 6 am that day is AEDT
        assert_eq!(
            next_at(&alarm(6, 0, &[7]), now, &syd, &Rules::default()),
            Some(utc("2026-10-03T19:00:00Z"))
        );
        // a one-off for 2:30 am that night
        let mut once = alarm(2, 30, &[]);
        once.date = "2026-10-04".into();
        once.set_at = now;
        assert_eq!(
            next_at(&once, now, &syd, &Rules::default()),
            Some(utc("2026-10-03T16:30:00Z"))
        );
    }

    #[test]
    fn london_and_new_york() {
        let lon = tz("Europe/London");
        // 29 March 2026: 1 am GMT becomes 2 am BST; 1:30 am rings at 2:30 am BST
        let gap = alarm(1, 30, &[7]);
        assert_eq!(
            next_at(&gap, utc("2026-03-27T00:00:00Z"), &lon, &Rules::default()),
            Some(utc("2026-03-29T01:30:00Z"))
        );
        assert_eq!(
            next_at(
                &alarm(7, 0, &[1]),
                utc("2026-03-28T00:00:00Z"),
                &lon,
                &Rules::default()
            ),
            Some(utc("2026-03-30T06:00:00Z"))
        );
        // 25 October 2026: 1:30 am happens twice: the first (BST)
        assert_eq!(
            next_at(&gap, utc("2026-10-23T00:00:00Z"), &lon, &Rules::default()),
            Some(utc("2026-10-25T00:30:00Z"))
        );
        let ny = tz("America/New_York");
        // 8 March 2026: 2:30 am doesn't exist: 3:30 am EDT
        assert_eq!(
            next_at(
                &alarm(2, 30, &[7]),
                utc("2026-03-06T00:00:00Z"),
                &ny,
                &Rules::default()
            ),
            Some(utc("2026-03-08T07:30:00Z"))
        );
        // 1 November 2026: 1:30 am twice: the first (EDT)
        assert_eq!(
            next_at(
                &alarm(1, 30, &[7]),
                utc("2026-10-30T00:00:00Z"),
                &ny,
                &Rules::default()
            ),
            Some(utc("2026-11-01T05:30:00Z"))
        );
        assert_eq!(
            next_at(
                &alarm(6, 0, &[1]),
                utc("2026-10-30T00:00:00Z"),
                &ny,
                &Rules::default()
            ),
            Some(utc("2026-11-02T11:00:00Z"))
        );
    }

    #[test]
    fn the_time_zone_changes() {
        // the same alarm rings at 6:30 local wherever the phone is
        let now = utc("2026-12-07T00:00:00Z");
        let a = weekdays();
        let bne = next_at(&a, now, &tz(BNE), &Rules::default());
        let lon = next_at(&a, now, &tz("Europe/London"), &Rules::default());
        assert_eq!(bne, Some(utc("2026-12-07T20:30:00Z")));
        assert_eq!(lon, Some(utc("2026-12-07T06:30:00Z")));
        // a one-off set in Brisbane at 8 am, then the phone flies to Perth (2 h behind): 9 am Perth time
        let mut once = alarm(9, 0, &[]);
        once.set_at = monday8am();
        assert_eq!(
            next_at(
                &once,
                monday8am(),
                &tz("Australia/Perth"),
                &Rules::default()
            ),
            Some(at("Australia/Perth", 2026, 12, 7, 9, 0))
        );
    }

    #[test]
    fn words() {
        let now = monday8am();
        let bne = tz(BNE);
        let next = at(BNE, 2026, 12, 8, 6, 0);
        assert_eq!(
            next_alarm_words(Some(next), at(BNE, 2026, 12, 7, 22, 30), &bne, false),
            "Next alarm in 7 h 30 min · Tue 6:00 am"
        );
        assert_eq!(next_alarm_words(None, now, &bne, false), "No alarms on");
        assert_eq!(rings_in_words(now + 27_000_000, now), "Rings in 7 h 30 min");
        assert_eq!(days_text(&weekdays(), now, &bne), "Weekdays");
        assert_eq!(days_text(&alarm(6, 0, &[6, 7]), now, &bne), "Weekends");
        assert_eq!(
            days_text(&alarm(6, 0, &[1, 2, 3, 4, 5, 6, 7]), now, &bne),
            "Every day"
        );
        assert_eq!(days_text(&alarm(6, 0, &[3, 1]), now, &bne), "Mon, Wed");
        let mut once = alarm(9, 0, &[]);
        once.set_at = now;
        assert_eq!(days_text(&once, now, &bne), "Today");
        once.hour = 7;
        assert_eq!(days_text(&once, now, &bne), "Tomorrow");
        once.date = "2026-12-19".into();
        assert_eq!(days_text(&once, now, &bne), "Sat 19 Dec 2026");
        once.date = String::new();
        once.set_at = at(BNE, 2026, 12, 9, 8, 0);
        assert_eq!(days_text(&once, now, &bne), "Thursday");
        let mut work = weekdays();
        work.label = "Work".into();
        assert_eq!(
            missed_words(&work, at(BNE, 2026, 12, 7, 6, 0), &bne, false),
            "Work at 6:00 am didn't ring: the phone was off or restarting."
        );
        assert_eq!(
            missed_words(&weekdays(), at(BNE, 2026, 12, 7, 6, 0), &bne, true),
            "Alarm at 6:00 didn't ring: the phone was off or restarting."
        );
    }

    #[test]
    fn notices_before_a_ring() {
        let ring = monday8am();
        assert_eq!(upcoming_at(ring, 120), Some(ring - 2 * 3_600_000));
        assert_eq!(upcoming_at(ring, 0), None);
        let mut wake = weekdays();
        wake.kind = crate::record::WAKE.into();
        wake.sleep_minutes = 480;
        assert_eq!(
            bedtime_reminder_at(&wake, ring, 30),
            Some(ring - 510 * 60_000)
        );
        wake.bedtime = false;
        assert_eq!(bedtime_reminder_at(&wake, ring, 30), None);
        assert_eq!(bedtime_reminder_at(&weekdays(), ring, 30), None);
        assert_eq!(early_at(ring, true, 15, true), Some(ring - 15 * 60_000));
        assert_eq!(early_at(ring, true, 500, false), Some(ring - 120 * 60_000));
        assert_eq!(early_at(ring, false, 15, true), Some(ring - 20 * 60_000));
        assert_eq!(early_at(ring, false, 15, false), None);
    }

    #[test]
    fn missed_rings() {
        let now = monday8am();
        assert!(!is_missed(now - 60_000, now));
        assert!(is_missed(now - 6 * 60_000, now));
        assert!(!is_missed(now - 13 * 3_600_000, now));
        assert!(!is_missed(0, now));
    }

    #[test]
    fn the_next_of_many() {
        let a = weekdays();
        let b = alarm(6, 0, &[2]);
        let list = [a, b];
        let (first, when) =
            next_of(&list, monday8am(), &tz(BNE), &Rules::default()).unwrap_or((&list[0], 0));
        assert_eq!(first.hour, 6);
        assert_eq!(first.minute, 0);
        assert_eq!(when, at(BNE, 2026, 12, 8, 6, 0));
        assert_eq!(next_of(&[], monday8am(), &tz(BNE), &Rules::default()), None);
    }
}
