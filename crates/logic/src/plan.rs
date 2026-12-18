//! Every ring, worked out from the alarms and handed to the shell at once (`alarm::plan`), after every change: the
//! editor, a switch, a group's switch, Quick nap, pausing, a snooze or a stop, a restart. The locked copy and Clock's
//! state are written at the same time, so the phone always holds the next ring of every alarm, before the first
//! unlock too (the handover's §7).

use std::collections::BTreeSet;

use clock::record::{is_music, safe_sound, Alarm};
use clock::schedule::{next_at, Rules};
use clock::vibes::Vibe;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use plenty_shell::alarm::{HandOver, Ring, Vibration};

use crate::keep::{locked_copy, Clock, LOCKED_FILE};
use crate::phone::Phone;

/// A snooze's ring id: the alarm's id and this.
pub const SNOOZE_SUFFIX: &str = "#snooze";
/// "Are you awake?" got no answer: the alarm rings again with this id (the alarm's id and this).
pub const AGAIN_SUFFIX: &str = "#again";
/// Get louder slowly: from 5% to full in about a minute (0.20.4: a twentieth more every 3 seconds).
pub const FADE_SECS: u32 = 57;
/// Where it starts.
pub const FADE_FROM: f32 = 0.05;

/// The phone's time zone (UTC if the phone names one the database hasn't got).
pub fn tz(phone: &dyn Phone) -> TimeZone {
    clock::world::zone(&phone.zone()).unwrap_or(TimeZone::UTC)
}

/// The day `ms` falls on in `tz`.
pub fn day_of(ms: i64, tz: &TimeZone) -> Date {
    jiff::Timestamp::from_millisecond(ms)
        .map(|t| t.to_zoned(tz.clone()).date())
        .unwrap_or(Date::constant(2026, 1, 1))
}

/// The alarm a ring id is for, and whether it's a ring again (a snooze's id has [`SNOOZE_SUFFIX`], "Are you
/// awake?"'s [`AGAIN_SUFFIX`]).
pub fn alarm_id(ring_id: &str) -> (&str, bool) {
    match ring_id
        .strip_suffix(SNOOZE_SUFFIX)
        .or_else(|| ring_id.strip_suffix(AGAIN_SUFFIX))
    {
        Some(id) => (id, true),
        None => (ring_id, false),
    }
}

/// The holidays calendar's days, when any alarm skips them.
pub fn holidays(phone: &dyn Phone, clock: &Clock) -> BTreeSet<Date> {
    let cal = clock.settings.int("holidays_calendar");
    if cal < 0 || !clock.alarms().iter().any(|(_, a)| a.holidays) {
        return BTreeSet::new();
    }
    phone
        .holidays(cal)
        .into_iter()
        .filter_map(|(y, m, d)| Date::new(y, m, d).ok())
        .collect()
}

/// The rules every alarm rings by: groups off, paused, holidays.
pub fn rules(clock: &Clock, today: Date, holidays: BTreeSet<Date>) -> Rules {
    let off = if clock.has_store() {
        clock.off_groups()
    } else {
        clock.state.off_groups.clone()
    };
    Rules::new(off, &clock.settings.text("paused_until"), holidays, today)
}

/// When an alarm rings next (None when it won't).
pub fn next_of(phone: &dyn Phone, clock: &Clock, a: &Alarm) -> Option<i64> {
    let now = phone.now();
    let tz = tz(phone);
    let r = rules(clock, day_of(now, &tz), holidays(phone, clock));
    next_at(a, now, &tz, &r)
}

/// The sound a ring plays: the alarm's own, else Settings', else "" (the phone's alarm sound). Plenty Music can't
/// play through the shell's ringing yet, so it rings the phone's sound (never silence).
pub fn sound_for(a: &Alarm, settings: &clock::settings::Settings) -> String {
    let own = safe_sound(&a.sound);
    if !own.is_empty() && !is_music(&own) {
        return own;
    }
    let s = safe_sound(&settings.text("alarm_sound"));
    if !s.is_empty() && !is_music(&s) {
        return s;
    }
    String::new()
}

/// The vibration a ring plays: the alarm's own pattern, else Settings', with 0.20.4's timings (none when off).
pub fn vibration_for(a: &Alarm, settings: &clock::settings::Settings) -> Vibration {
    if !a.vibrate {
        return Vibration::none();
    }
    let v = Vibe::parse(&a.pattern).unwrap_or_else(|| settings.vibration());
    let amps = v.amplitudes(true).unwrap_or(&[]);
    Vibration::new(v.timings(true), amps).unwrap_or_default()
}

/// One ring: everything the shell needs to ring it without the app.
pub fn ring_for(ring_id: &str, a: &Alarm, at: i64, clock: &Clock, snoozes_done: i64) -> Ring {
    let s = &clock.settings;
    // the screen shows the time big already: the line under it is the label, or the alarm's kind
    let text = if a.label.trim().is_empty() {
        crate::w(if a.is_wake() {
            "clk_type_wake"
        } else {
            "clk_type_standard"
        })
    } else {
        a.label.trim().to_string()
    };
    let can = clock::snooze::can_snooze(s.int("snooze_limit"), snoozes_done);
    let mins = clock::snooze::minutes(
        a.snooze,
        s.int("snooze"),
        s.bool("snooze_shorter"),
        snoozes_done,
    );
    let louder = s.bool("louder");
    let (aid, _) = alarm_id(ring_id);
    let challenge = crate::events::challenge_of(clock, aid);
    Ring {
        title: crate::w("clk_alarm"),
        text,
        snooze: if can {
            crate::fill("clk_snooze_for", &[&mins.to_string()])
        } else {
            String::new()
        },
        stop: crate::w("clk_stop"),
        sound: sound_for(a, s),
        fade_secs: if louder { FADE_SECS } else { 0 },
        fade_from: if louder { FADE_FROM } else { 1.0 },
        vibration: vibration_for(a, s),
        stop_after_min: u32::try_from(s.int("silence_after")).unwrap_or(10),
        flip: s.text("flip") != "off",
        shake: s.text("shake") == "snooze" || challenge == "shake",
        background: clock.state.bar,
        accent: clock.state.accent,
        channel: "ringing".into(),
        open: "alarms".into(),
        app_screen: true,
        stop_opens: challenge != "off",
        // waking up to Plenty Music (as 0.20.4): the shell asks Music to play, getting louder slowly, and rings the
        // alarm sound after 15 seconds if Music hasn't started (never silence); a snooze pauses Music
        hand_over: HandOver::from_sound(&a.sound, FADE_SECS),
        ..Ring::new(ring_id, at)
    }
}

/// Every ring now: each alarm's next ring, and each snooze still to come.
pub fn rings(phone: &dyn Phone, clock: &Clock) -> Vec<Ring> {
    let now = phone.now();
    let tz = tz(phone);
    let r = rules(clock, day_of(now, &tz), holidays(phone, clock));
    let mut out = Vec::new();
    for (id, a) in clock.alarms() {
        let done = clock.state.snoozes.get(id).map_or(0, |s| s.done);
        if let Some(at) = next_at(a, now, &tz, &r) {
            out.push(ring_for(id, a, at, clock, 0));
        }
        if let Some(s) = clock.state.snoozes.get(id) {
            if s.until > now {
                out.push(ring_for(
                    &format!("{id}{SNOOZE_SUFFIX}"),
                    a,
                    s.until,
                    clock,
                    done,
                ));
            }
        }
    }
    out.extend(crate::timers::rings(phone, clock));
    out.sort_by_key(|r| r.at);
    out
}

/// Plans every ring through the shell and writes the locked copy and Clock's state. Every change ends here.
pub fn replan(phone: &dyn Phone, clock: &mut Clock) -> Vec<Ring> {
    let now = phone.now();
    // snoozes for alarms gone, or long over and not ringing any more, are forgotten
    let ids: BTreeSet<String> = clock
        .alarms()
        .iter()
        .map(|(id, _)| id.to_string())
        .collect();
    clock
        .state
        .snoozes
        .retain(|id, s| ids.contains(id) && (s.until == 0 || s.until > now - 12 * 3_600_000));
    let rings = rings(phone, clock);
    if phone.plan(&rings).is_err() {
        phone.log("plan: the shell refused it");
    }
    if clock.has_store() {
        let copy = locked_copy(&clock.records);
        if phone.device_write(LOCKED_FILE, copy.as_bytes()).is_err() {
            phone.log("plan: the locked copy wasn't written");
        }
    }
    if phone.plan_due(&crate::extras::dues(phone, clock)).is_err() {
        phone.log("plan: the wake-ups were refused");
    }
    crate::timers::show_note(phone, &crate::timers::load(phone));
    phone.widgets_changed(&tile_line(phone, clock, &rings));
    clock.save_state(phone);
    // anything changed here waits to go to Plenty Connect: a sync a few seconds from now
    if let Some(store) = clock.store() {
        if crate::sync::wants_soon(&store) {
            phone.run_soon(crate::sync::JOB, crate::sync::SOON_SECONDS);
        }
        // and to your other phones and the folder, when what they'd get changed
        let seen = crate::othersync::fingerprint(&clock.records, &clock.settings);
        let key = "othersync.seen";
        if plenty_model::source::Ledger::get(store.as_ref(), key)
            .ok()
            .flatten()
            .as_deref()
            != Some(seen.as_str())
        {
            let _ = plenty_model::source::Ledger::put(store.as_ref(), key, &seen);
            phone.other_sync_soon();
        }
    }
    phone.log(&format!("plan: {} rings", rings.len()));
    rings
}

/// The next alarm's ring (not a timer's), if any.
pub fn next_alarm(rings: &[Ring]) -> Option<&Ring> {
    rings
        .iter()
        .filter(|r| crate::timers::timer_of(&r.id).is_none())
        .min_by_key(|r| r.at)
}

/// The tile's line: the next alarm ("Tue 6:00 am"), or nothing.
pub fn tile_line(phone: &dyn Phone, clock: &Clock, rings: &[Ring]) -> String {
    next_alarm(rings)
        .map(|r| clock::schedule::day_and_time(r.at, &tz(phone), clock.state.h24))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::{Fake, MONDAY_8AM};

    fn clock_with(phone: &Fake, dir: &std::path::Path, alarms: &[(&str, i8, bool)]) -> Clock {
        let mut c = Clock::open(phone, Some(dir));
        for (id, h, on) in alarms {
            let mut a = Alarm::new(phone.now());
            a.hour = *h;
            a.on = *on;
            a.days = (1..=7).collect();
            c.put_alarm(phone, id, a);
        }
        c
    }

    #[test]
    fn every_alarm_on_gets_its_next_ring_and_the_locked_copy_is_written() {
        let dir = tempfile::tempdir().unwrap();
        let phone = Fake::new();
        let mut c = clock_with(
            &phone,
            dir.path(),
            &[("a", 6, true), ("b", 9, true), ("c", 7, false)],
        );
        let rings = replan(&phone, &mut c);
        assert_eq!(rings.len(), 2);
        // 9 am today comes before 6 am tomorrow
        assert_eq!(rings[0].id, "b");
        assert_eq!(rings[0].at - MONDAY_8AM, 3_600_000);
        assert_eq!(rings[1].at - MONDAY_8AM, 22 * 3_600_000);
        assert_eq!(phone.last_plan(), rings);
        let copy: serde_json::Value = serde_json::from_str(&phone.file(LOCKED_FILE)).unwrap();
        assert_eq!(copy.as_array().unwrap().len(), 3);
    }

    #[test]
    fn ring_words_and_settings() {
        let dir = tempfile::tempdir().unwrap();
        let phone = Fake::new();
        let mut c = clock_with(&phone, dir.path(), &[]);
        let mut a = Alarm::new(phone.now());
        a.label = "Work".into();
        a.pattern = "heartbeat".into();
        a.sound = "plentymusic:liked".into();
        c.settings
            .set("snooze_limit", &serde_json::json!(2))
            .unwrap();
        let r = ring_for("x", &a, 5, &c, 0);
        assert_eq!(r.text, "Work");
        assert_eq!(r.snooze, "Snooze 10 min");
        assert_eq!(r.sound, "", "Plenty Music rings the phone's sound for now");
        assert_eq!(r.vibration.timings, vec![0, 110, 120, 160, 900]);
        assert_eq!((r.fade_secs, r.fade_from), (FADE_SECS, FADE_FROM));
        assert_eq!(r.stop_after_min, 10);
        assert!(!r.flip && !r.shake);
        assert_eq!(ring_for("x", &a, 5, &c, 2).snooze, "", "no snoozes left");
        a.vibrate = false;
        assert!(ring_for("x", &a, 5, &c, 0).vibration.is_none());
        c.settings.set("louder", &serde_json::json!(false)).unwrap();
        c.settings.set("flip", &serde_json::json!("stop")).unwrap();
        let r = ring_for("x", &a, 5, &c, 0);
        assert_eq!((r.fade_secs, r.fade_from), (0, 1.0));
        assert!(r.flip);
    }

    #[test]
    fn group_off_and_paused_alarms_dont_ring() {
        let dir = tempfile::tempdir().unwrap();
        let phone = Fake::new();
        let mut c = clock_with(&phone, dir.path(), &[]);
        c.put_group(
            &phone,
            "g",
            clock::record::Group {
                name: "Night shift".into(),
                on: false,
                order: 0,
                extra: Default::default(),
            },
        );
        let mut a = Alarm::new(phone.now());
        a.days = (1..=7).collect();
        a.group = "g".into();
        c.put_alarm(&phone, "a", a);
        assert!(replan(&phone, &mut c).is_empty());
        let mut a2 = Alarm::new(phone.now());
        a2.days = (1..=7).collect();
        c.put_alarm(&phone, "b", a2);
        assert_eq!(replan(&phone, &mut c).len(), 1);
        c.settings
            .set("paused_until", &serde_json::json!("2026-12-20"))
            .unwrap();
        let rings = replan(&phone, &mut c);
        assert_eq!(rings.len(), 1);
        assert!(rings[0].at > MONDAY_8AM + 12 * 86_400_000);
    }

    #[test]
    fn a_snooze_is_its_own_ring() {
        let dir = tempfile::tempdir().unwrap();
        let phone = Fake::new();
        let mut c = clock_with(&phone, dir.path(), &[("a", 6, true)]);
        c.state.snoozes.insert(
            "a".into(),
            crate::keep::Snooze {
                until: MONDAY_8AM + 600_000,
                done: 1,
            },
        );
        let rings = replan(&phone, &mut c);
        assert_eq!(rings[0].id, "a#snooze");
        assert_eq!(alarm_id(&rings[0].id), ("a", true));
        assert_eq!(rings[1].id, "a");
    }
}
