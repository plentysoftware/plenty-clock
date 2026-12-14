//! The Timer and Stopwatch tabs' state, this phone's only (never synced; 0.20.4 kept it the same way), in
//! device-protected storage so a timer still rings after a restart before the first unlock:
//!
//! - **Running timers** (`clock-timers.json`, 0.20.4's list): each running one is a planned ring through the shell
//!   (`timer:<id>`), set with every other ring in [`crate::plan::replan`], with one ongoing "Timers counting down"
//!   notification.
//! - **The interval timer** (`clock-interval.json`): rounds of work and rest; the shell's beeps keep time and show
//!   its notification.
//! - **The stopwatch** (`clock-stopwatch.json`): only a start time, so it keeps going with the app closed, with an
//!   ongoing notification counting up while it runs.
//!
//! Saved timers and saved times are records in the store (they sync): see [`crate::keep::Clock::presets`].

use clock::record::{Item, TimerPreset};
use clock::stopwatch::Stopwatch;
use clock::timers::{interval_settings, phase, Phase, Running};
use plenty_shell::alarm::{Ring, Vibration};
use plenty_shell::beeps::{Beeps, Step};
use serde_json::{json, Value};

use crate::keep::{new_id, Clock};
use crate::phone::{Note, Phone};
use crate::{fill, w};

/// The running timers' file.
pub const TIMERS_FILE: &str = "clock-timers.json";
/// The interval timer's file.
pub const INTERVAL_FILE: &str = "clock-interval.json";
/// The stopwatch's file.
pub const STOPWATCH_FILE: &str = "clock-stopwatch.json";
/// A timer's ring id: this, then the timer's id.
pub const RING_PREFIX: &str = "timer:";
/// The "Timers counting down" notification (0.20.4's number).
pub const TIMERS_NOTE: i32 = 7001;
/// The stopwatch's notification.
pub const STOPWATCH_NOTE: i32 = 7002;

/// The running timers, as kept.
pub fn load(phone: &dyn Phone) -> Vec<Running> {
    phone
        .device_read(TIMERS_FILE)
        .and_then(|b| String::from_utf8(b).ok())
        .map(|t| clock::timers::list_from_text(&t))
        .unwrap_or_default()
}

/// Keeps the running timers.
pub fn save(phone: &dyn Phone, list: &[Running]) {
    let text = clock::timers::list_to_text(list);
    if phone.device_write(TIMERS_FILE, text.as_bytes()).is_err() {
        phone.log("timers: not written");
    }
}

/// A timer's ring id.
pub fn ring_id(id: &str) -> String {
    format!("{RING_PREFIX}{id}")
}

/// The timer a ring id is for, if it's a timer's.
pub fn timer_of(ring_id: &str) -> Option<&str> {
    ring_id.strip_prefix(RING_PREFIX)
}

/// A timer's ring: "Timer", its name (or "Time's up"), "+1 min" (or "Keep going" for a repeating one) and Stop (or
/// "Stop repeating"), the timer's sound (else Settings' timer sound, else the phone's), Pulse, the app's own ringing
/// screen at the Timer tab.
pub fn ring_for(t: &Running, at: i64, clock: &Clock) -> Ring {
    let s = &clock.settings;
    let sound = if t.sound.is_empty() {
        clock::record::safe_sound(&s.text("timer_sound"))
    } else {
        t.sound.clone()
    };
    let v = clock::vibes::Vibe::Pulse;
    Ring {
        title: w("clk_timer"),
        text: if t.label.trim().is_empty() {
            w("clk_times_up")
        } else {
            t.label.trim().to_string()
        },
        snooze: w(if t.repeat {
            "clk_keep_going"
        } else {
            "clk_add_minute"
        }),
        stop: w(if t.repeat {
            "clk_stop_repeating"
        } else {
            "clk_stop"
        }),
        sound: if clock::record::is_music(&sound) {
            String::new()
        } else {
            sound
        },
        vibration: Vibration::new(v.timings(true), v.amplitudes(true).unwrap_or(&[]))
            .unwrap_or_default(),
        stop_after_min: u32::try_from(s.int("silence_after")).unwrap_or(10),
        background: clock.state.bar,
        accent: clock.state.accent,
        channel: "ringing".into(),
        open: "timer".into(),
        app_screen: true,
        ..Ring::new(&ring_id(&t.id), at)
    }
}

/// Every running timer's ring. A timer whose end went by long ago without ringing (the phone was off) is stopped at
/// 0 and kept so (0.20.4's rule); one that ended in the last 10 minutes rings straight away.
pub fn rings(phone: &dyn Phone, clock: &Clock) -> Vec<Ring> {
    let now = phone.now();
    let list = load(phone);
    let fresh = clock::timers::stop_stale(&list, now);
    if fresh != list {
        save(phone, &fresh);
    }
    let ringing = phone.ringing();
    fresh
        .iter()
        .filter(|t| ringing.as_deref() != Some(ring_id(&t.id).as_str()))
        .filter_map(|t| t.ring_at(now).map(|at| ring_for(t, at, clock)))
        .collect()
}

/// The "Timers counting down" notification: the soonest running timer counting down (with how many are running),
/// or none.
pub fn show_note(phone: &dyn Phone, list: &[Running]) {
    let now = phone.now();
    let mut running: Vec<&Running> = list
        .iter()
        .filter(|t| t.running && t.ends_at > now)
        .collect();
    running.sort_by_key(|t| t.ends_at);
    let Some(first) = running.first() else {
        phone.cancel_note(TIMERS_NOTE);
        return;
    };
    let name = if first.label.trim().is_empty() {
        w("clk_timer")
    } else {
        first.label.trim().to_string()
    };
    let (title, text) = if running.len() > 1 {
        (
            fill("clk_timers_running", &[&running.len().to_string()]),
            name,
        )
    } else {
        (name, w("clk_timer_running"))
    };
    phone.notify(&Note {
        id: TIMERS_NOTE,
        channel: "timers".into(),
        title,
        text,
        ongoing: true,
        clock: Some((first.ends_at, true)),
        open: "timer".into(),
        silent: true,
        ..Note::default()
    });
}

fn change(phone: &dyn Phone, clock: &mut Clock, id: &str, f: impl Fn(&Running) -> Running) {
    let list: Vec<Running> = load(phone)
        .iter()
        .map(|t| if t.id == id { f(t) } else { t.clone() })
        .collect();
    save(phone, &list);
    crate::plan::replan(phone, clock);
}

/// Starts a timer of `seconds` (a name, repeating, its own sound). Gives its id.
pub fn start(
    phone: &dyn Phone,
    clock: &mut Clock,
    seconds: i64,
    label: &str,
    repeat: bool,
    sound: &str,
) -> String {
    let id = new_id(None);
    let mut list = load(phone);
    let label: String = label
        .trim()
        .chars()
        .take(clock::record::MAX_LABEL)
        .collect();
    list.push(Running::start(
        &id,
        seconds,
        &label,
        repeat,
        sound,
        phone.now(),
    ));
    save(phone, &list);
    crate::plan::replan(phone, clock);
    id
}

/// Pauses a timer.
pub fn pause(phone: &dyn Phone, clock: &mut Clock, id: &str) {
    let now = phone.now();
    change(phone, clock, id, |t| t.pause(now));
}

/// Carries on with a paused timer (one stopped at 0 starts again from its full time).
pub fn resume(phone: &dyn Phone, clock: &mut Clock, id: &str) {
    let now = phone.now();
    change(phone, clock, id, |t| {
        if t.left <= 0 {
            t.reset().resume(now)
        } else {
            t.resume(now)
        }
    });
}

/// A minute more (one stopped at 0 carries on for a minute).
pub fn add_minute(phone: &dyn Phone, clock: &mut Clock, id: &str) {
    let now = phone.now();
    change(phone, clock, id, |t| {
        if !t.running && t.left <= 0 {
            Running {
                left: 0,
                ..t.clone()
            }
            .resume(now)
            .add_minute(now)
        } else {
            t.add_minute(now)
        }
    });
}

/// Back to its full time, paused.
pub fn reset(phone: &dyn Phone, clock: &mut Clock, id: &str) {
    change(phone, clock, id, Running::reset);
}

/// Takes a timer off the list.
pub fn remove(phone: &dyn Phone, clock: &mut Clock, id: &str) {
    let list: Vec<Running> = load(phone).into_iter().filter(|t| t.id != id).collect();
    save(phone, &list);
    crate::plan::replan(phone, clock);
}

/// A timer rang: a repeating one starts its next round straight away; any other stops at 0, kept on the list so it
/// can have a minute more or start again. (The caller plans again.)
pub fn fired(phone: &dyn Phone, id: &str) {
    let now = phone.now();
    let list: Vec<Running> = load(phone)
        .iter()
        .map(|t| {
            if t.id != id {
                t.clone()
            } else if t.repeat {
                t.again(now)
            } else {
                t.finished()
            }
        })
        .collect();
    save(phone, &list);
}

/// A ringing timer answered: `more` is "+1 min" (or "Keep going": a repeating one already started its next round),
/// else Stop (a repeating one stops repeating: back to its full time, paused). (The caller plans again.)
pub fn answered(phone: &dyn Phone, id: &str, more: bool) {
    let now = phone.now();
    let list: Vec<Running> = load(phone)
        .iter()
        .map(|t| {
            if t.id != id {
                t.clone()
            } else if t.repeat {
                if more {
                    t.clone()
                } else {
                    t.reset()
                }
            } else if more {
                Running {
                    left: 0,
                    ..t.clone()
                }
                .resume(now)
                .add_minute(now)
            } else {
                t.finished()
            }
        })
        .collect();
    save(phone, &list);
}

/// The "of 7 min" (or "Repeats · of 4 h") words on a running timer's card.
pub fn of_words(t: &Running) -> String {
    let of = fill("clk_of", &[&clock::format::hms_short(t.total)]);
    if t.repeat {
        format!("{} · {of}", w("clk_repeats"))
    } else {
        of
    }
}

/// How far through a timer is (0 to 1).
pub fn progress(t: &Running, now: i64) -> f32 {
    if t.total <= 0 {
        return 0.0;
    }
    let done = (t.total - t.left_now(now)).clamp(0, t.total);
    done as f32 / t.total as f32
}

// ---------------------------------------------------------------- saved timers

/// Keeps a saved timer (new with `id` None, at the end).
pub fn save_preset(
    phone: &dyn Phone,
    clock: &mut Clock,
    id: Option<&str>,
    seconds: i64,
    label: &str,
    repeat: bool,
) -> String {
    let order = match id.and_then(|i| clock.presets().into_iter().find(|(p, _)| *p == i)) {
        Some((_, p)) => p.order,
        None => clock
            .presets()
            .iter()
            .map(|(_, p)| p.order + 1)
            .max()
            .unwrap_or(0),
    };
    let label: String = label
        .trim()
        .chars()
        .take(clock::record::MAX_LABEL)
        .collect();
    let mut p = match id.and_then(|i| clock.presets().into_iter().find(|(x, _)| *x == i)) {
        Some((_, p)) => p.clone(),
        None => TimerPreset::new(seconds, &label, order),
    };
    p.seconds = seconds.clamp(1, 100 * 3600);
    p.label = label;
    p.repeat = repeat;
    p.order = order;
    let id = id.map_or_else(|| new_id(clock.prefix.as_deref()), str::to_string);
    clock.put_item(phone, &id, Item::Timer(p));
    crate::plan::replan(phone, clock);
    id
}

/// Moves a saved timer one place earlier (`by` -1) or later (1).
pub fn move_preset(phone: &dyn Phone, clock: &mut Clock, id: &str, by: i64) {
    let mut list: Vec<(String, TimerPreset)> = clock
        .presets()
        .into_iter()
        .map(|(i, p)| (i.to_string(), p.clone()))
        .collect();
    let Some(at) = list.iter().position(|(i, _)| i == id) else {
        return;
    };
    let to = at as i64 + by;
    if to < 0 || to >= list.len() as i64 {
        return;
    }
    let item = list.remove(at);
    list.insert(to as usize, item);
    for (n, (i, mut p)) in list.into_iter().enumerate() {
        if p.order != n as i64 {
            p.order = n as i64;
            clock.put_item(phone, &i, Item::Timer(p));
        }
    }
    crate::plan::replan(phone, clock);
}

/// A saved timer's chip: "Eggs · 7 min", or "5 min".
pub fn preset_words(p: &TimerPreset) -> String {
    let time = clock::format::hms_short(p.seconds * 1000);
    if p.label.trim().is_empty() {
        time
    } else {
        format!("{} · {time}", p.label.trim())
    }
}

/// The first saved timers that have no saved timer yet: 1, 5 and 10 minutes, as 0.20.4 started with.
pub fn first_presets(phone: &dyn Phone, clock: &mut Clock) {
    if !clock.presets().is_empty() || clock.state.presets_made {
        return;
    }
    for (n, secs) in [60, 300, 600].into_iter().enumerate() {
        let id = new_id(clock.prefix.as_deref());
        clock.put_item(
            phone,
            &id,
            Item::Timer(TimerPreset::new(secs, "", n as i64)),
        );
    }
    clock.state.presets_made = true;
    clock.save_state(phone);
}

// ---------------------------------------------------------------- the interval timer

/// The interval timer going: when it started, and its work, rest and rounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Interval {
    /// When it started (ms).
    pub started: i64,
    /// Seconds of work.
    pub work: i64,
    /// Seconds of rest.
    pub rest: i64,
    /// Rounds.
    pub rounds: i64,
}

impl Interval {
    /// Where it's up to at `now`.
    pub fn phase(&self, now: i64) -> Phase {
        phase(self.work, self.rest, self.rounds, now - self.started)
    }

    /// The beeps for the whole run: one for go, two for rest, three at the end, each step's notification counting
    /// down to its end.
    pub fn beeps(&self) -> Beeps {
        let (work, rest, rounds) = interval_settings(self.work, self.rest, self.rounds);
        let mut steps = Vec::new();
        let mut at = self.started;
        for r in 1..=rounds {
            let end = at + work * 1000;
            steps.push(Step {
                at,
                beeps: 1,
                text: fill(
                    "clk_interval_work_round",
                    &[&r.to_string(), &rounds.to_string()],
                ),
                until: end,
            });
            at = end;
            if r < rounds && rest > 0 {
                let end = at + rest * 1000;
                steps.push(Step {
                    at,
                    beeps: 2,
                    text: fill(
                        "clk_interval_rest_round",
                        &[&r.to_string(), &rounds.to_string()],
                    ),
                    until: end,
                });
                at = end;
            }
        }
        steps.push(Step {
            at,
            beeps: 3,
            text: w("clk_intervals_done"),
            until: 0,
        });
        Beeps {
            channel: "intervals".into(),
            title: w("clk_intervals"),
            stop: w("clk_stop"),
            open: "timer".into(),
            steps,
        }
    }
}

/// The interval timer going, if it is.
pub fn interval(phone: &dyn Phone) -> Option<Interval> {
    let text = phone
        .device_read(INTERVAL_FILE)
        .and_then(|b| String::from_utf8(b).ok())?;
    let v: Value = serde_json::from_str(&text).ok()?;
    let n = |k: &str| v.get(k).and_then(Value::as_i64);
    let started = n("started").filter(|s| *s > 0)?;
    let (work, rest, rounds) = interval_settings(n("work")?, n("rest").unwrap_or(0), n("rounds")?);
    Some(Interval {
        started,
        work,
        rest,
        rounds,
    })
}

/// Starts the interval timer with Settings' work, rest and rounds.
pub fn interval_start(phone: &dyn Phone, clock: &Clock) -> Interval {
    let s = &clock.settings;
    let (work, rest, rounds) = interval_settings(
        s.int("interval_work"),
        s.int("interval_rest"),
        s.int("interval_rounds"),
    );
    let iv = Interval {
        started: phone.now(),
        work,
        rest,
        rounds,
    };
    let text =
        json!({"started": iv.started, "work": work, "rest": rest, "rounds": rounds}).to_string();
    if phone.device_write(INTERVAL_FILE, text.as_bytes()).is_err() {
        phone.log("interval: not written");
    }
    phone.beeps_start(&iv.beeps());
    iv
}

/// Carries on an interval timer started at `started` (the takeover), with its beeps.
pub fn put_interval(phone: &dyn Phone, started: i64, work: i64, rest: i64, rounds: i64) {
    let (work, rest, rounds) = clock::timers::interval_settings(work, rest, rounds);
    let iv = Interval {
        started,
        work,
        rest,
        rounds,
    };
    let text =
        json!({"started": iv.started, "work": work, "rest": rest, "rounds": rounds}).to_string();
    if phone.device_write(INTERVAL_FILE, text.as_bytes()).is_err() {
        phone.log("interval: not written");
    }
    phone.beeps_start(&iv.beeps());
}

/// Stops the interval timer (`tell_shell`: the beeps are still going).
pub fn interval_stop(phone: &dyn Phone, tell_shell: bool) {
    if phone.device_write(INTERVAL_FILE, b"{}").is_err() {
        phone.log("interval: not cleared");
    }
    if tell_shell {
        phone.beeps_stop();
    }
}

// ---------------------------------------------------------------- the stopwatch

/// The stopwatch, as kept.
pub fn stopwatch(phone: &dyn Phone) -> Stopwatch {
    let Some(text) = phone
        .device_read(STOPWATCH_FILE)
        .and_then(|b| String::from_utf8(b).ok())
    else {
        return Stopwatch::default();
    };
    let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    let n = |k: &str| v.get(k).and_then(Value::as_i64).unwrap_or(0).max(0);
    Stopwatch {
        started: n("started"),
        before: n("before"),
        laps: v
            .get("laps")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_i64)
                    .take(clock::record::MAX_LAPS)
                    .collect()
            })
            .unwrap_or_default(),
    }
}

/// Keeps the stopwatch, with its notification (counting up while it runs, "Paused" at its time when not).
pub fn save_stopwatch(phone: &dyn Phone, sw: &Stopwatch) {
    let text = json!({"started": sw.started, "before": sw.before, "laps": sw.laps}).to_string();
    if phone.device_write(STOPWATCH_FILE, text.as_bytes()).is_err() {
        phone.log("stopwatch: not written");
    }
    if sw.running() {
        phone.notify(&Note {
            id: STOPWATCH_NOTE,
            channel: "timers".into(),
            title: w("clk_stopwatch"),
            text: if sw.laps.is_empty() {
                w("clk_timer_running")
            } else {
                crate::count("clk_laps", sw.laps.len() as i64)
            },
            ongoing: true,
            clock: Some((sw.started - sw.before, false)),
            open: "stopwatch".into(),
            silent: true,
            ..Note::default()
        });
    } else {
        phone.cancel_note(STOPWATCH_NOTE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::{Fake, MONDAY_8AM};

    fn setup() -> (tempfile::TempDir, Fake, Clock) {
        let dir = tempfile::tempdir().unwrap();
        let phone = Fake::new();
        let c = Clock::open(&phone, Some(dir.path()));
        (dir, phone, c)
    }

    #[test]
    fn a_running_timer_is_a_planned_ring_with_its_notification() {
        let (_d, phone, mut c) = setup();
        let id = start(&phone, &mut c, 420, "Eggs", false, "");
        let plan = phone.last_plan();
        let r = plan.iter().find(|r| r.id == ring_id(&id)).unwrap();
        assert_eq!(r.at, MONDAY_8AM + 420_000);
        assert_eq!(r.text, "Eggs");
        assert_eq!(r.snooze, "+1 min");
        assert!(r.app_screen);
        assert_eq!(r.open, "timer");
        let note = phone.notes.borrow().last().cloned().unwrap();
        assert_eq!(note.id, TIMERS_NOTE);
        assert!(note.ongoing);
        assert_eq!(note.clock, Some((MONDAY_8AM + 420_000, true)));
        // paused: no ring, no notification
        pause(&phone, &mut c, &id);
        assert!(phone.last_plan().iter().all(|r| r.id != ring_id(&id)));
        assert!(phone.cancelled.borrow().contains(&TIMERS_NOTE));
        // resumed later: rings the time that was left
        phone.now.set(MONDAY_8AM + 1_000_000);
        resume(&phone, &mut c, &id);
        let at = phone
            .last_plan()
            .iter()
            .find(|r| r.id == ring_id(&id))
            .unwrap()
            .at;
        assert_eq!(at, MONDAY_8AM + 1_000_000 + 420_000);
    }

    #[test]
    fn ringing_timers_stop_at_nought_or_go_round_again() {
        let (_d, phone, mut c) = setup();
        let once = start(&phone, &mut c, 60, "", false, "");
        let again = start(&phone, &mut c, 120, "Medicine", true, "");
        phone.now.set(MONDAY_8AM + 60_000);
        fired(&phone, &once);
        let t = load(&phone).into_iter().find(|t| t.id == once).unwrap();
        assert!(!t.running && t.left == 0);
        // +1 min from the ringing screen: a minute from now
        answered(&phone, &once, true);
        let t = load(&phone).into_iter().find(|t| t.id == once).unwrap();
        assert!(t.running);
        assert_eq!(t.ends_at, MONDAY_8AM + 120_000);
        // a repeating one starts again; Stop repeating puts it back to its full time, paused
        phone.now.set(MONDAY_8AM + 120_000);
        fired(&phone, &again);
        let t = load(&phone).into_iter().find(|t| t.id == again).unwrap();
        assert!(t.running && t.rounds == 1);
        let ring = ring_for(&t, t.ends_at, &c);
        assert_eq!(ring.snooze, "Keep going");
        assert_eq!(ring.stop, "Stop repeating");
        answered(&phone, &again, false);
        let t = load(&phone).into_iter().find(|t| t.id == again).unwrap();
        assert!(!t.running && t.left == 120_000);
        remove(&phone, &mut c, &again);
        assert_eq!(load(&phone).len(), 1);
    }

    #[test]
    fn a_timer_long_past_its_end_stops_quietly() {
        let (_d, phone, mut c) = setup();
        let id = start(&phone, &mut c, 60, "", false, "");
        phone.now.set(MONDAY_8AM + 60_000 + 11 * 60_000);
        let rings = rings(&phone, &c);
        assert!(rings.iter().all(|r| r.id != ring_id(&id)));
        assert_eq!(load(&phone)[0].left, 0);
    }

    #[test]
    fn saved_timers_are_records_in_order() {
        let (_d, phone, mut c) = setup();
        first_presets(&phone, &mut c);
        assert_eq!(c.presets().len(), 3);
        let words: Vec<String> = c.presets().iter().map(|(_, p)| preset_words(p)).collect();
        assert_eq!(words, vec!["1 min", "5 min", "10 min"]);
        let eggs = save_preset(&phone, &mut c, None, 420, "Eggs", false);
        assert_eq!(preset_words(c.presets()[3].1), "Eggs · 7 min");
        move_preset(&phone, &mut c, &eggs, -1);
        assert_eq!(c.presets()[2].0, eggs);
        // made once only, even when all are removed
        let ids: Vec<String> = c.presets().iter().map(|(i, _)| i.to_string()).collect();
        for i in ids {
            c.delete(&phone, &i, true);
        }
        first_presets(&phone, &mut c);
        assert!(c.presets().is_empty());
    }

    #[test]
    fn the_interval_timer_beeps_each_change() {
        let (_d, phone, mut c) = setup();
        c.settings.set("interval_work", &json!(40)).unwrap();
        c.settings.set("interval_rest", &json!(20)).unwrap();
        c.settings.set("interval_rounds", &json!(2)).unwrap();
        let iv = interval_start(&phone, &c);
        let b = phone.beeps.borrow().clone().unwrap();
        let beeps: Vec<u8> = b.steps.iter().map(|s| s.beeps).collect();
        assert_eq!(beeps, vec![1, 2, 1, 3]);
        assert_eq!(b.steps[1].at, MONDAY_8AM + 40_000);
        assert_eq!(b.steps[3].text, "All done. Well done!");
        assert_eq!(b.steps[1].text, "Rest · round 1 of 2");
        assert_eq!(interval(&phone), Some(iv));
        assert!(!iv.phase(MONDAY_8AM + 45_000).work);
        interval_stop(&phone, true);
        assert!(interval(&phone).is_none());
        assert!(phone.beeps.borrow().is_none());
    }

    #[test]
    fn the_stopwatch_keeps_going_with_its_notification() {
        let (_d, phone, _c) = setup();
        let mut sw = stopwatch(&phone);
        sw.start(MONDAY_8AM);
        save_stopwatch(&phone, &sw);
        phone.now.set(MONDAY_8AM + 5_000);
        let mut back = stopwatch(&phone);
        assert_eq!(back.elapsed(phone.now()), 5_000);
        let note = phone.notes.borrow().last().cloned().unwrap();
        assert_eq!(note.clock, Some((MONDAY_8AM, false)));
        back.lap(phone.now());
        back.pause(MONDAY_8AM + 7_000);
        save_stopwatch(&phone, &back);
        assert!(phone.cancelled.borrow().contains(&STOPWATCH_NOTE));
        assert_eq!(stopwatch(&phone).laps, vec![5_000]);
        assert_eq!(stopwatch(&phone).elapsed(MONDAY_8AM + 99_000), 7_000);
    }
}
