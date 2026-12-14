//! The Alarms tab (the handover's §5.1 and §4 #1 to #3): the group chips, the pinned items, the group labels with
//! their switches, the alarm cards, and everything the tab does: a card's switch, a group's switch, holding cards
//! (Delete, Make a copy, Move to a group, Skip the next one or Don't skip, Stop snoozing), ⋮ (Pause all alarms or
//! Turn alarms back on, Quick nap, New group), and holding a chip (Rename, Remove group). Every change plans the rings
//! again ([`crate::plan::replan`]).

use std::collections::BTreeSet;

use clock::format::{day_short, month_short, time_text};
use clock::record::{parse_date, Alarm, Group};
use clock::schedule::{next_alarm_words, paused_words, skip_next};

use crate::keep::{new_id, Clock};
use crate::phone::{Phone, MISSED_NOTE};
use crate::plan::{day_of, holidays, next_of, replan, rules, tz};
use crate::warning;

/// How times and days are shown (Format, Language and region).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Look {
    /// A 24-hour clock.
    pub h24: bool,
    /// The week's first day (1 Sunday .. 7 Saturday).
    pub first_day: i32,
}

impl Default for Look {
    fn default() -> Self {
        Look {
            h24: false,
            first_day: 2,
        }
    }
}

/// One alarm's card.
#[derive(Debug, Clone, PartialEq)]
pub struct CardView {
    /// The alarm's id.
    pub id: String,
    /// "6:00".
    pub time: String,
    /// "am", "pm", or "" on a 24-hour clock.
    pub half: String,
    /// A wake-up alarm (the ☀ "Wake-up").
    pub wake: bool,
    /// The line: "Wake-up · Work", the label, "Off with its group".
    pub line: String,
    /// The days, from the region's first day; empty for a one-off.
    pub days: Vec<plenty_ui::days::Day>,
    /// The days, spoken.
    pub days_spoken: String,
    /// The status line in the accent ("Once · Tue 15 Dec", "Snoozed until 6:10 am", "Skips public holidays").
    pub status: String,
    /// The switch.
    pub on: bool,
    /// Held (chosen).
    pub chosen: bool,
    /// All of it in words, for a screen reader.
    pub spoken: String,
}

/// A line on the tab.
#[derive(Debug, Clone, PartialEq)]
pub enum Line {
    /// A group's label (with its switch), or "Not in a group" (without).
    Label {
        /// The group's id ("" for Not in a group).
        group: String,
        /// The words.
        name: String,
        /// Its switch.
        on: bool,
        /// Has a switch.
        switch: bool,
    },
    /// An alarm.
    Card(CardView),
}

/// A pinned item and what tapping it does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pin {
    /// The next alarm (not tappable).
    Next,
    /// Paused: tap to turn alarms back on.
    Paused,
    /// The missed-alarm note: tap to clear it.
    Missed,
    /// The next calendar event (Settings › Alarms): tap opens it in the calendar.
    Event,
}

/// The next event's words: "Dentist · Today, 3:00 pm", "Show · Tomorrow, all day", "Tuesday, 9:30 am", "Tue 23 Dec,
/// 9:30 am" (0.20.4's).
pub fn event_words(
    e: &crate::phone::CalEvent,
    now: i64,
    tz: &jiff::tz::TimeZone,
    h24: bool,
) -> String {
    let ts = |ms: i64| jiff::Timestamp::from_millisecond(ms).unwrap_or(jiff::Timestamp::UNIX_EPOCH);
    let today = ts(now).to_zoned(tz.clone()).date();
    let begin = if e.all_day {
        ts(e.begin).to_zoned(jiff::tz::TimeZone::UTC)
    } else {
        ts(e.begin).to_zoned(tz.clone())
    };
    let day = begin.date();
    let gap = (day - today).get_days();
    let day_words = match gap {
        0 => crate::w("clk_today"),
        1 => crate::w("clk_tomorrow"),
        2..=6 => clock::format::day_full(clock::format::day_number(day)).to_string(),
        _ => clock::format::short_date(day),
    };
    let time = if e.all_day {
        crate::w("clk_all_day")
    } else {
        clock::format::time_text(begin.hour(), begin.minute(), h24)
    };
    let title = if e.title.trim().is_empty() {
        crate::w("clk_no_title")
    } else {
        e.title
            .trim()
            .chars()
            .take(clock::record::MAX_LABEL)
            .collect()
    };
    format!(
        "{title} · {}",
        crate::fill("clk_event_when", &[&day_words, &time])
    )
}

/// One pinned item.
#[derive(Debug, Clone, PartialEq)]
pub struct Pinned {
    /// Its words.
    pub text: String,
    /// Its icon's name.
    pub icon: &'static str,
    /// What it is.
    pub pin: Pin,
}

/// The whole tab.
#[derive(Debug, Clone, PartialEq)]
pub struct TabView {
    /// The chips: All, then each group.
    pub chips: Vec<String>,
    /// The group ids behind the chips after All.
    pub chip_groups: Vec<String>,
    /// The warning card, if something would stop alarms ringing.
    pub warning: Option<warning::Card>,
    /// The pinned items.
    pub pinned: Vec<Pinned>,
    /// The labels and cards.
    pub lines: Vec<Line>,
    /// No alarms at all ("No alarms yet").
    pub empty: bool,
}

fn ui_day(engine_day: i8) -> i32 {
    // the engine: 1 Monday .. 7 Sunday; plenty-ui: 1 Sunday .. 7 Saturday
    i32::from(engine_day) % 7 + 1
}

/// "Tue 15 Dec".
fn short_day(d: jiff::civil::Date) -> String {
    format!(
        "{} {} {}",
        day_short(clock::format::day_number(d)),
        d.day(),
        month_short(d.month())
    )
}

/// One alarm's card.
pub fn card(
    phone: &dyn Phone,
    clock: &Clock,
    id: &str,
    a: &Alarm,
    look: Look,
    chosen: bool,
) -> CardView {
    let now = phone.now();
    let tz = tz(phone);
    let full = time_text(a.hour, a.minute, look.h24);
    let (time, half) = match full.split_once(' ') {
        Some((t, h)) => (t.to_string(), h.to_string()),
        None => (full.clone(), String::new()),
    };
    let group_off = !a.group.is_empty() && clock.group(&a.group).is_some_and(|g| !g.on);
    let mut parts = Vec::new();
    if a.is_wake() {
        parts.push(crate::w("clk_type_wake_short"));
    }
    if !a.label.trim().is_empty() {
        parts.push(a.label.trim().to_string());
    }
    if group_off {
        parts.push(crate::w("clk_group_off_note"));
    }
    let days = if a.days.is_empty() {
        Vec::new()
    } else {
        plenty_ui::days::week(look.first_day, |d| a.days.iter().any(|x| ui_day(*x) == d))
    };
    let days_spoken = if days.is_empty() {
        String::new()
    } else {
        plenty_ui::days::spoken(&days)
    };
    let mut status = String::new();
    if let Some(s) = clock.state.snoozes.get(id).filter(|s| s.until > now) {
        let t = jiff::Timestamp::from_millisecond(s.until)
            .map(|t| t.to_zoned(tz.clone()))
            .ok();
        if let Some(t) = t {
            status = crate::fill(
                "clk_snoozed_until",
                &[&time_text(t.hour(), t.minute(), look.h24)],
            );
        }
    } else if a.on && a.skip_until > now {
        status = crate::w("clk_skipping_next");
    } else if a.days.is_empty() {
        // a one-off: "Once · Tue 15 Dec", on its set date or the day it would ring
        let day = if !a.date.is_empty() {
            parse_date(&a.date)
        } else {
            let mut on = a.clone();
            on.on = true;
            let r = rules(clock, day_of(now, &tz), Default::default());
            clock::schedule::next_at(&on, now, &tz, &r).map(|at| day_of(at, &tz))
        };
        status = match day {
            Some(d) => crate::fill("clk_once_on", &[&short_day(d)]),
            None => crate::w("clk_once"),
        };
    } else if a.holidays {
        status = crate::w("clk_skips_holidays");
    }
    let on = a.on && !group_off;
    let spoken = [
        full.clone(),
        parts.join(", "),
        days_spoken.clone(),
        status.clone(),
        crate::w(if on { "clk_on_title" } else { "clk_off" }),
    ]
    .into_iter()
    .filter(|s| !s.is_empty())
    .collect::<Vec<_>>()
    .join(". ");
    CardView {
        id: id.to_string(),
        time,
        half,
        wake: a.is_wake(),
        line: parts.join(" · "),
        days,
        days_spoken,
        status,
        on,
        chosen,
        spoken,
    }
}

fn sorted(mut v: Vec<(&str, &Alarm)>) -> Vec<(String, Alarm)> {
    v.sort_by_key(|(_, a)| (a.hour, a.minute));
    v.into_iter()
        .map(|(id, a)| (id.to_string(), a.clone()))
        .collect()
}

/// The tab: `chip` 0 is All, then each group in order; `chosen` the held cards.
pub fn view(
    phone: &dyn Phone,
    clock: &Clock,
    chip: usize,
    chosen: &BTreeSet<String>,
    look: Look,
) -> TabView {
    let now = phone.now();
    let tz = tz(phone);
    let groups: Vec<(String, Group)> = clock
        .groups()
        .into_iter()
        .map(|(id, g)| (id.to_string(), g.clone()))
        .collect();
    let mut chips = vec![crate::w("clk_all_alarms")];
    chips.extend(groups.iter().map(|(_, g)| g.name.clone()));
    let chip_groups: Vec<String> = groups.iter().map(|(id, _)| id.clone()).collect();
    let alarms = sorted(clock.alarms());
    let known: BTreeSet<&str> = chip_groups.iter().map(String::as_str).collect();
    let mut lines = Vec::new();
    let only = chip.checked_sub(1).and_then(|i| chip_groups.get(i));
    for (gid, g) in &groups {
        if only.is_some_and(|o| o != gid) {
            continue;
        }
        lines.push(Line::Label {
            group: gid.clone(),
            name: g.name.clone(),
            on: g.on,
            switch: true,
        });
        for (id, a) in alarms.iter().filter(|(_, a)| &a.group == gid) {
            lines.push(Line::Card(card(
                phone,
                clock,
                id,
                a,
                look,
                chosen.contains(id),
            )));
        }
    }
    if only.is_none() {
        let loose: Vec<&(String, Alarm)> = alarms
            .iter()
            .filter(|(_, a)| a.group.is_empty() || !known.contains(a.group.as_str()))
            .collect();
        if !loose.is_empty() && !groups.is_empty() {
            lines.push(Line::Label {
                group: String::new(),
                name: crate::w("clk_not_in_group"),
                on: true,
                switch: false,
            });
        }
        for (id, a) in loose {
            lines.push(Line::Card(card(
                phone,
                clock,
                id,
                a,
                look,
                chosen.contains(id),
            )));
        }
    }
    let r = rules(clock, day_of(now, &tz), holidays(phone, clock));
    let any_on = clock.alarms().iter().any(|(_, a)| a.on);
    let next = clock
        .alarms()
        .iter()
        .filter_map(|(id, a)| {
            let regular = clock::schedule::next_at(a, now, &tz, &r);
            let snoozed = clock
                .state
                .snoozes
                .get(*id)
                .map(|s| s.until)
                .filter(|u| *u > now);
            match (regular, snoozed) {
                (Some(x), Some(y)) => Some(x.min(y)),
                (x, y) => x.or(y),
            }
        })
        .min();
    let mut pinned = Vec::new();
    if !alarms.is_empty() {
        pinned.push(Pinned {
            text: next_alarm_words(next, now, &tz, look.h24),
            icon: "alarm",
            pin: Pin::Next,
        });
    }
    if let Some(p) = r.paused_until {
        pinned.push(Pinned {
            text: paused_words(p),
            icon: "pause",
            pin: Pin::Paused,
        });
    }
    if let Some((id, at)) = &clock.state.missed {
        if now - at < clock::schedule::MISSED_WINDOW_MS {
            let a = clock.alarm(id).cloned().unwrap_or_else(|| Alarm::new(0));
            pinned.push(Pinned {
                text: clock::schedule::missed_words(&a, *at, &tz, look.h24),
                icon: "bell",
                pin: Pin::Missed,
            });
        }
    }
    if clock.settings.bool("next_event") && phone.calendar_allowed() {
        if let Some(e) = phone.next_event() {
            pinned.push(Pinned {
                text: event_words(&e, now, &tz, look.h24),
                icon: "calendar",
                pin: Pin::Event,
            });
        }
    }
    TabView {
        chips,
        chip_groups,
        warning: warning::card(&warning::problems(phone), any_on),
        pinned,
        lines,
        empty: alarms.is_empty(),
    }
}

/// "Rings in 7 h 30 min" for an alarm, when it rings.
pub fn rings_in(phone: &dyn Phone, clock: &Clock, a: &Alarm) -> Option<String> {
    next_of(phone, clock, a).map(|at| clock::schedule::rings_in_words(at, phone.now()))
}

/// A card's switch. Turning one on in a group that's off turns the group on too. Gives what to say.
pub fn set_on(phone: &dyn Phone, clock: &mut Clock, id: &str, on: bool) -> Option<String> {
    let mut a = clock.alarm(id)?.clone();
    let mut said = None;
    a.on = on;
    if on {
        a.skip_until = 0;
        if a.days.is_empty() && a.date.is_empty() {
            // a one-off rings at the next time after it's turned on
            a.set_at = phone.now();
        }
        if let Some(g) = clock.group(&a.group).filter(|g| !g.on).cloned() {
            let name = g.name.clone();
            let mut g = g;
            g.on = true;
            let gid = a.group.clone();
            clock.put_group(phone, &gid, g);
            said = Some(crate::fill("clk_group_turned_on", &[&name]));
        }
    } else {
        clock.state.snoozes.remove(id);
    }
    clock.put_alarm(phone, id, a.clone());
    replan(phone, clock);
    if on && said.is_none() {
        said = rings_in(phone, clock, &a);
    }
    said
}

/// A group's switch: "Work week: alarms on".
pub fn set_group_on(phone: &dyn Phone, clock: &mut Clock, gid: &str, on: bool) -> Option<String> {
    let mut g = clock.group(gid)?.clone();
    g.on = on;
    let name = g.name.clone();
    clock.put_group(phone, gid, g);
    replan(phone, clock);
    Some(crate::fill(
        if on {
            "clk_group_now_on"
        } else {
            "clk_group_now_off"
        },
        &[&name],
    ))
}

/// Deletes the chosen alarms (to the recycle bin with `bin`). Gives what to say.
pub fn delete(phone: &dyn Phone, clock: &mut Clock, ids: &[String], bin: bool) -> String {
    for id in ids {
        clock.delete(phone, id, bin);
    }
    replan(phone, clock);
    crate::w(if bin {
        "clk_moved_to_bin"
    } else {
        "clk_deleted"
    })
}

/// Undo: the alarms come back from the bin.
pub fn undo_delete(phone: &dyn Phone, clock: &mut Clock, ids: &[String]) {
    for id in ids {
        clock.put_back(phone, id);
    }
    replan(phone, clock);
}

/// Make a copy of each chosen alarm.
pub fn copy(phone: &dyn Phone, clock: &mut Clock, ids: &[String]) -> Vec<String> {
    let mut made = Vec::new();
    for id in ids {
        if let Some(mut a) = clock.alarm(id).cloned() {
            a.set_at = phone.now();
            let new = new_id(clock.prefix.as_deref());
            clock.put_alarm(phone, &new, a);
            made.push(new);
        }
    }
    replan(phone, clock);
    made
}

/// Moves the chosen alarms into a group ("" for none).
pub fn move_to_group(phone: &dyn Phone, clock: &mut Clock, ids: &[String], gid: &str) {
    for id in ids {
        if let Some(mut a) = clock.alarm(id).cloned() {
            a.group = gid.to_string();
            clock.put_alarm(phone, id, a);
        }
    }
    replan(phone, clock);
}

/// Whether every chosen alarm is skipping its next ring (⋮ then says Don't skip).
pub fn all_skipping(phone: &dyn Phone, clock: &Clock, ids: &[String]) -> bool {
    let now = phone.now();
    !ids.is_empty()
        && ids
            .iter()
            .all(|id| clock.alarm(id).is_some_and(|a| a.skip_until > now))
}

/// Whether any chosen alarm is snoozed (⋮ then offers Stop snoozing).
pub fn any_snoozed(phone: &dyn Phone, clock: &Clock, ids: &[String]) -> bool {
    let now = phone.now();
    ids.iter()
        .any(|id| clock.state.snoozes.get(id).is_some_and(|s| s.until > now))
}

/// Skip the next one (or, when all are skipping, Don't skip).
pub fn toggle_skip(phone: &dyn Phone, clock: &mut Clock, ids: &[String]) -> String {
    let undo = all_skipping(phone, clock, ids);
    let now = phone.now();
    let tz = tz(phone);
    let r = rules(clock, day_of(now, &tz), holidays(phone, clock));
    for id in ids {
        let Some(a) = clock.alarm(id).cloned() else {
            continue;
        };
        let changed = if undo {
            let mut b = a.clone();
            b.skip_until = 0;
            Some(b)
        } else {
            skip_next(&a, now, &tz, &r)
        };
        if let Some(b) = changed {
            clock.put_alarm(phone, id, b);
        }
    }
    replan(phone, clock);
    crate::w(if undo {
        "clk_not_skipping"
    } else {
        "clk_skipping_set"
    })
}

/// Stop snoozing the chosen alarms.
pub fn stop_snoozing(phone: &dyn Phone, clock: &mut Clock, ids: &[String]) -> String {
    for id in ids {
        clock.state.snoozes.remove(id);
    }
    replan(phone, clock);
    crate::w("clk_stopped_snoozing")
}

/// Pause all alarms until a day (y, m, d).
pub fn pause_until(phone: &dyn Phone, clock: &mut Clock, day: (i16, i8, i8)) -> Option<String> {
    let d = jiff::civil::Date::new(day.0, day.1, day.2).ok()?;
    let text = format!("{:04}-{:02}-{:02}", d.year(), d.month(), d.day());
    clock
        .settings
        .set("paused_until", &serde_json::Value::from(text))
        .ok()?;
    clock.save_settings(phone);
    replan(phone, clock);
    Some(paused_words(d))
}

/// Turn alarms back on.
pub fn resume(phone: &dyn Phone, clock: &mut Clock) -> String {
    clock.settings.reset("paused_until");
    clock.save_settings(phone);
    replan(phone, clock);
    crate::w("clk_alarms_resumed")
}

/// The Quick nap choices, in minutes (0.20.4's).
pub const NAP_MINUTES: [i64; 7] = [10, 15, 20, 30, 45, 60, 90];

/// Quick nap: a one-off alarm in so many minutes. Gives "Rings in 30 min".
pub fn nap(phone: &dyn Phone, clock: &mut Clock, minutes: i64) -> Option<String> {
    let now = phone.now();
    let tz = tz(phone);
    let at = jiff::Timestamp::from_millisecond(now + minutes * 60_000)
        .ok()?
        .to_zoned(tz);
    let mut a = Alarm::new(now);
    a.hour = at.hour();
    a.minute = at.minute();
    a.label = crate::w("clk_nap_label");
    let id = new_id(clock.prefix.as_deref());
    clock.put_alarm(phone, &id, a.clone());
    replan(phone, clock);
    rings_in(phone, clock, &a)
}

/// A new group, last in order.
pub fn new_group(phone: &dyn Phone, clock: &mut Clock, name: &str) -> Option<String> {
    let name: String = name.trim().chars().take(clock::record::MAX_LABEL).collect();
    if name.is_empty() {
        return None;
    }
    let order = clock
        .groups()
        .iter()
        .map(|(_, g)| g.order)
        .max()
        .map_or(0, |o| o + 1);
    let id = new_id(clock.prefix.as_deref());
    clock.put_group(
        phone,
        &id,
        Group {
            name,
            on: true,
            order,
            extra: Default::default(),
        },
    );
    replan(phone, clock);
    Some(id)
}

/// Renames a group.
pub fn rename_group(phone: &dyn Phone, clock: &mut Clock, gid: &str, name: &str) {
    let name: String = name.trim().chars().take(clock::record::MAX_LABEL).collect();
    if name.is_empty() {
        return;
    }
    if let Some(mut g) = clock.group(gid).cloned() {
        g.name = name;
        clock.put_group(phone, gid, g);
    }
    replan(phone, clock);
}

/// Removes a group: its alarms stay, just not in a group.
pub fn remove_group(phone: &dyn Phone, clock: &mut Clock, gid: &str, bin: bool) {
    let inside: Vec<String> = clock
        .alarms()
        .iter()
        .filter(|(_, a)| a.group == gid)
        .map(|(id, _)| id.to_string())
        .collect();
    for id in &inside {
        if let Some(mut a) = clock.alarm(id).cloned() {
            a.group.clear();
            clock.put_alarm(phone, id, a);
        }
    }
    clock.delete(phone, gid, bin);
    replan(phone, clock);
}

/// The missed-alarm note was seen: it goes, with its notification.
pub fn clear_missed(phone: &dyn Phone, clock: &mut Clock) {
    clock.state.missed = None;
    phone.cancel_note(MISSED_NOTE);
    clock.save_state(phone);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::{Fake, MONDAY_8AM};

    fn alarm(h: i8, m: i8, days: &[i8]) -> Alarm {
        let mut a = Alarm::new(MONDAY_8AM);
        a.hour = h;
        a.minute = m;
        a.days = days.iter().copied().collect();
        a
    }

    fn setup(dir: &std::path::Path, phone: &Fake) -> Clock {
        let mut c = Clock::open(phone, Some(dir));
        c.put_group(
            phone,
            "work",
            Group {
                name: "Work week".into(),
                on: true,
                order: 0,
                extra: Default::default(),
            },
        );
        c.put_group(
            phone,
            "night",
            Group {
                name: "Night shift".into(),
                on: false,
                order: 1,
                extra: Default::default(),
            },
        );
        let mut w = alarm(6, 0, &[1, 2, 3, 4, 5]);
        w.kind = clock::record::WAKE.into();
        w.group = "work".into();
        w.holidays = true;
        c.put_alarm(phone, "wake", w);
        let mut l = alarm(6, 20, &[1, 2, 3, 4, 5]);
        l.label = "Leave for work".into();
        l.group = "work".into();
        c.put_alarm(phone, "leave", l);
        let mut n = alarm(14, 30, &[1, 2, 3, 4, 5, 6, 7]);
        n.kind = clock::record::WAKE.into();
        n.group = "night".into();
        c.put_alarm(phone, "shift", n);
        let mut b = alarm(19, 15, &[]);
        b.label = "Bins out".into();
        b.date = "2026-12-15".into();
        c.put_alarm(phone, "bins", b);
        c
    }

    #[test]
    fn the_tab_as_the_mock_up() {
        let dir = tempfile::tempdir().unwrap();
        let phone = Fake::new();
        let c = setup(dir.path(), &phone);
        let v = view(&phone, &c, 0, &BTreeSet::new(), Look::default());
        assert_eq!(v.chips, vec!["All", "Work week", "Night shift"]);
        assert!(v.warning.is_none());
        assert_eq!(v.pinned[0].text, "Next alarm in 22 h 0 min · Tue 6:00 am");
        let kinds: Vec<String> = v
            .lines
            .iter()
            .map(|l| match l {
                Line::Label { name, .. } => format!("[{name}]"),
                Line::Card(c) => format!("{}{}", c.time, c.half),
            })
            .collect();
        assert_eq!(
            kinds,
            vec![
                "[Work week]",
                "6:00am",
                "6:20am",
                "[Night shift]",
                "2:30pm",
                "[Not in a group]",
                "7:15pm"
            ]
        );
        let Line::Card(wake) = &v.lines[1] else {
            panic!()
        };
        assert_eq!(wake.line, "Wake-up");
        assert_eq!(wake.status, "Skips public holidays");
        assert_eq!(wake.days.iter().filter(|d| d.on).count(), 5);
        assert_eq!(wake.days[0].letter, "M");
        let Line::Card(night) = &v.lines[4] else {
            panic!()
        };
        assert_eq!(night.line, "Wake-up · Off with its group");
        assert!(!night.on);
        let Line::Card(bins) = &v.lines[6] else {
            panic!()
        };
        assert_eq!(bins.status, "Once · Tue 15 Dec");
        assert!(bins.days.is_empty());
        // the Work week chip shows only its alarms
        let w = view(&phone, &c, 1, &BTreeSet::new(), Look::default());
        assert_eq!(w.lines.len(), 3);
        // 24-hour clock
        let h = view(
            &phone,
            &c,
            2,
            &BTreeSet::new(),
            Look {
                h24: true,
                first_day: 1,
            },
        );
        let Line::Card(n) = &h.lines[1] else { panic!() };
        assert_eq!((n.time.as_str(), n.half.as_str()), ("14:30", ""));
        assert_eq!(n.days[0].letter, "S");
    }

    #[test]
    fn every_change_on_the_tab_plans_the_rings() {
        let dir = tempfile::tempdir().unwrap();
        let phone = Fake::new();
        let mut c = setup(dir.path(), &phone);
        let ids = vec!["leave".to_string()];
        let mut n = phone.plan_count();
        let mut planned = |what: &str, phone: &Fake| {
            assert!(phone.plan_count() > n, "{what} didn't plan the rings");
            n = phone.plan_count();
        };
        assert_eq!(set_on(&phone, &mut c, "leave", false), None);
        planned("a switch off", &phone);
        assert_eq!(
            set_on(&phone, &mut c, "leave", true).as_deref(),
            Some("Rings in 22 h 20 min")
        );
        planned("a switch on", &phone);
        assert_eq!(
            set_group_on(&phone, &mut c, "work", false).as_deref(),
            Some("Work week: alarms off")
        );
        planned("a group switch", &phone);
        set_group_on(&phone, &mut c, "work", true);
        planned("a group switch on", &phone);
        assert!(nap(&phone, &mut c, 30).is_some());
        planned("Quick nap", &phone);
        assert!(pause_until(&phone, &mut c, (2027, 1, 2)).is_some());
        planned("Pause all alarms", &phone);
        resume(&phone, &mut c);
        planned("Turn alarms back on", &phone);
        toggle_skip(&phone, &mut c, &ids);
        planned("Skip the next one", &phone);
        assert!(all_skipping(&phone, &c, &ids));
        toggle_skip(&phone, &mut c, &ids);
        planned("Don't skip", &phone);
        assert!(!all_skipping(&phone, &c, &ids));
        let copies = copy(&phone, &mut c, &ids);
        planned("Make a copy", &phone);
        move_to_group(&phone, &mut c, &copies, "night");
        planned("Move to a group", &phone);
        stop_snoozing(&phone, &mut c, &ids);
        planned("Stop snoozing", &phone);
        delete(&phone, &mut c, &copies, true);
        planned("Delete", &phone);
        undo_delete(&phone, &mut c, &copies);
        planned("Undo", &phone);
        let g = new_group(&phone, &mut c, "School holidays").unwrap();
        planned("New group", &phone);
        rename_group(&phone, &mut c, &g, "Holidays");
        planned("Rename", &phone);
        remove_group(&phone, &mut c, "night", true);
        planned("Remove group", &phone);
        assert!(
            c.alarm("shift").unwrap().group.is_empty(),
            "its alarms stay"
        );
    }

    #[test]
    fn turning_on_an_alarm_in_a_group_thats_off_turns_the_group_on() {
        let dir = tempfile::tempdir().unwrap();
        let phone = Fake::new();
        let mut c = setup(dir.path(), &phone);
        let said = set_on(&phone, &mut c, "shift", true).unwrap();
        assert_eq!(said, "Night shift is on again (this alarm is in it)");
        assert!(c.group("night").unwrap().on);
        assert!(phone.last_plan().iter().any(|r| r.id == "shift"));
    }

    #[test]
    fn pinned_paused_and_missed() {
        let dir = tempfile::tempdir().unwrap();
        let phone = Fake::new();
        let mut c = setup(dir.path(), &phone);
        pause_until(&phone, &mut c, (2027, 1, 2));
        c.state.missed = Some(("leave".into(), MONDAY_8AM - 100 * 60_000));
        let v = view(&phone, &c, 0, &BTreeSet::new(), Look::default());
        let pins: Vec<Pin> = v.pinned.iter().map(|p| p.pin).collect();
        assert_eq!(pins, vec![Pin::Next, Pin::Paused, Pin::Missed]);
        assert_eq!(
            v.pinned[1].text,
            "All alarms paused until 2 January. Tap to turn them back on."
        );
        assert_eq!(
            v.pinned[2].text,
            "Leave for work at 6:20 am didn't ring: the phone was off or restarting."
        );
        clear_missed(&phone, &mut c);
        let v = view(&phone, &c, 0, &BTreeSet::new(), Look::default());
        assert_eq!(v.pinned.len(), 2);
    }

    #[test]
    fn empty_and_warning() {
        let dir = tempfile::tempdir().unwrap();
        let phone = Fake::new();
        let c = Clock::open(&phone, Some(dir.path()));
        let v = view(&phone, &c, 0, &BTreeSet::new(), Look::default());
        assert!(v.empty && v.pinned.is_empty() && v.lines.is_empty());
        phone.exact.set(false);
        assert!(
            view(&phone, &c, 0, &BTreeSet::new(), Look::default())
                .warning
                .is_none(),
            "no alarm on"
        );
        let c = setup(dir.path(), &phone);
        assert!(view(&phone, &c, 0, &BTreeSet::new(), Look::default())
            .warning
            .is_some());
    }
}
