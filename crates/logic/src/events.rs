//! The shell's alarm events, handled the way 0.20.4's ringing did: a ring fired (a one-off turns itself off), Snooze
//! (the engine's snooze rules), Stop, "Stop ringing after" ran out (it snoozes, as 0.20.4's did, or stops when no
//! snoozes are left), a ring missed while the phone was off (the pinned note and a notification), a restart, and the
//! volume keys, turning the phone over and shaking, by Settings › Ringing. Every one ends by planning the rings again.
//!
//! Before the first unlock the store can't be read: the alarms come from the locked copy and a one-off that rang is
//! remembered, to be turned off in the real list after unlock ([`crate::keep::Clock::open`]).

use clock::schedule::after_ring;
use plenty_shell::alarm::Event;

use crate::keep::{Clock, Snooze};
use crate::phone::{Note, Phone, MISSED_NOTE};
use crate::plan::{alarm_id, replan, tz, AGAIN_SUFFIX};
use crate::timers::timer_of;

/// How a ringing alarm or timer was answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// Snooze (an alarm), "+1 min" or "Keep going" (a timer).
    Snooze,
    /// Stop (an alarm, once proved awake), Stop or "Stop repeating" (a timer).
    Stop,
}

/// The answer to the ring `ring_id`, from the app's own ringing screen or the shell's notification (the ringing has
/// already stopped): an alarm by the engine's snooze rules, then "Are you awake?" and the read-out after a stop; a
/// timer a minute more, its next round, or stopped. Plans again.
pub fn answer(phone: &dyn Phone, clock: &mut Clock, ring_id: &str, how: Answer) {
    if let Some(t) = timer_of(ring_id) {
        crate::timers::answered(phone, t, how == Answer::Snooze);
        replan(phone, clock);
        return;
    }
    let (aid, _) = alarm_id(ring_id);
    let aid = aid.to_string();
    ha_jobs(
        phone,
        clock,
        if how == Answer::Snooze {
            "snoozed"
        } else {
            "stopped"
        },
        &aid,
    );
    match how {
        Answer::Snooze => {
            if !snooze(phone, clock, &aid) {
                stop(phone, clock, &aid);
            }
        }
        Answer::Stop => {
            stop(phone, clock, &aid);
            crate::extras::after_stop(phone, clock, &aid, ring_id.ends_with(AGAIN_SUFFIX));
        }
    }
    replan(phone, clock);
}

/// Home Assistant's scene and events for an alarm, as background jobs (never waited on).
fn ha_jobs(phone: &dyn Phone, clock: &Clock, what: &str, id: &str) {
    if let Some(a) = clock.alarm(id) {
        for job in crate::ha::jobs_for(&clock.settings, what, id, a) {
            phone.run_job(&job);
        }
    }
}

/// What a ringing alarm's own "Prove you're awake" is ("off", "type" or "shake"): its own, or Settings'.
pub fn challenge_of(clock: &Clock, id: &str) -> String {
    let own = clock
        .alarm(id)
        .map(|a| a.challenge.clone())
        .unwrap_or_default();
    if own == clock::record::DEFAULT || own.is_empty() {
        clock.settings.text("challenge")
    } else {
        own
    }
}

/// Snoozes the alarm `id` (its next snooze by the engine's rules). False when no snoozes are left.
pub fn snooze(phone: &dyn Phone, clock: &mut Clock, id: &str) -> bool {
    let Some(a) = clock.alarm(id).cloned() else {
        return false;
    };
    let s = &clock.settings;
    let done = clock.state.snoozes.get(id).map_or(0, |x| x.done);
    if !clock::snooze::can_snooze(s.int("snooze_limit"), done) {
        return false;
    }
    let mins = clock::snooze::minutes(a.snooze, s.int("snooze"), s.bool("snooze_shorter"), done);
    let until = clock::snooze::until(phone.now(), mins);
    clock.state.snoozes.insert(
        id.to_string(),
        Snooze {
            until,
            done: done + 1,
        },
    );
    true
}

/// Stops the alarm `id`: its snooze is over, and a one-off is off.
pub fn stop(phone: &dyn Phone, clock: &mut Clock, id: &str) {
    clock.state.snoozes.remove(id);
    rang(phone, clock, id);
}

/// After a ring: a one-off turns itself off; any skip is over.
fn rang(phone: &dyn Phone, clock: &mut Clock, id: &str) {
    if let Some(a) = clock.alarm(id).cloned() {
        let after = after_ring(&a);
        if after != a {
            clock.put_alarm(phone, id, after);
        }
    }
}

fn snooze_or_stop(phone: &dyn Phone, clock: &mut Clock, id: &str) {
    phone.stop_ringing();
    if !snooze(phone, clock, id) {
        stop(phone, clock, id);
    }
}

/// Handles one event from the shell, then plans every ring again.
pub fn handle(phone: &dyn Phone, clock: &mut Clock, event: &Event) {
    match event {
        Event::Fired { id } if timer_of(id).is_some() => {
            if let Some(t) = timer_of(id) {
                crate::timers::fired(phone, t);
            }
            phone.log("timer: fired");
        }
        Event::Fired { id } => {
            let (aid, was_snooze) = alarm_id(id);
            let aid = aid.to_string();
            if was_snooze {
                // ringing again: the count of snoozes stays for this ring
                if let Some(s) = clock.state.snoozes.get_mut(&aid) {
                    s.until = 0;
                }
            } else {
                // a fresh ring: snoozes start again
                clock
                    .state
                    .snoozes
                    .insert(aid.clone(), Snooze { until: 0, done: 0 });
                rang(phone, clock, &aid);
                ha_jobs(phone, clock, "rang", &aid);
            }
            phone.log("alarm: fired");
        }
        Event::Snooze { id } => return answer(phone, clock, id, Answer::Snooze),
        Event::Stop { id } => return answer(phone, clock, id, Answer::Stop),
        // a timer nobody answered: stopped at 0 already, or a repeating one's next round has started
        Event::TimedOut { id } if timer_of(id).is_some() => {}
        Event::Missed { id, .. } if timer_of(id).is_some() => {}
        Event::VolumeKey { id, up } if timer_of(id).is_some() => {
            match clock.settings.text("volume_buttons").as_str() {
                "snooze" | "stop" => {
                    phone.stop_ringing();
                    return answer(phone, clock, id, Answer::Stop);
                }
                _ => {
                    phone.step_alarm_volume(*up);
                    return;
                }
            }
        }
        Event::Flipped { id } | Event::Shaken { id, .. } if timer_of(id).is_some() => return,
        Event::Due { id } => {
            if !crate::extras::due(phone, clock, id) {
                return;
            }
        }
        Event::BeepsEnded { .. } => {
            crate::timers::interval_stop(phone, false);
            return;
        }
        Event::TimedOut { id } => {
            // "If nobody answers, an alarm snoozes" (0.20.4), until no snoozes are left
            let (aid, _) = alarm_id(id);
            let aid = aid.to_string();
            if !snooze(phone, clock, &aid) {
                stop(phone, clock, &aid);
            }
        }
        Event::Missed { id, at } => {
            let (aid, _) = alarm_id(id);
            let aid = aid.to_string();
            if let Some(a) = clock.alarm(&aid).cloned() {
                let words = clock::schedule::missed_words(&a, *at, &tz(phone), clock.state.h24);
                clock.state.missed = Some((aid.clone(), *at));
                phone.notify(&Note {
                    id: MISSED_NOTE,
                    channel: "missed".into(),
                    title: crate::w("clk_missed_title"),
                    text: words,
                    ..Note::default()
                });
                clock.state.snoozes.remove(&aid);
                rang(phone, clock, &aid);
            }
        }
        Event::Reset { .. } | Event::SpeechDone => {}
        Event::VolumeKey { id, up } => {
            let (aid, _) = alarm_id(id);
            let aid = aid.to_string();
            match clock.settings.text("volume_buttons").as_str() {
                "snooze" => snooze_or_stop(phone, clock, &aid),
                // with "Prove you're awake" the volume keys never stop it
                "stop" if challenge_of(clock, &aid) == "off" => {
                    phone.stop_ringing();
                    return answer(phone, clock, id, Answer::Stop);
                }
                "stop" => snooze_or_stop(phone, clock, &aid),
                _ => {
                    phone.step_alarm_volume(*up);
                    return;
                }
            }
        }
        Event::Flipped { id } => {
            let (aid, _) = alarm_id(id);
            let aid = aid.to_string();
            match clock.settings.text("flip").as_str() {
                // turning it over never gets round "Prove you're awake": it snoozes instead
                "stop" if challenge_of(clock, &aid) == "off" => {
                    phone.stop_ringing();
                    return answer(phone, clock, id, Answer::Stop);
                }
                "stop" | "snooze" => snooze_or_stop(phone, clock, &aid),
                _ => return,
            }
        }
        Event::Shaken { id, count } => {
            let (aid, _) = alarm_id(id);
            let aid = aid.to_string();
            // a firm shake or two snoozes, unless shaking is how this alarm is stopped
            if *count >= 2
                && clock.settings.text("shake") == "snooze"
                && challenge_of(clock, &aid) != "shake"
            {
                snooze_or_stop(phone, clock, &aid);
            } else {
                return;
            }
        }
    }
    replan(phone, clock);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::{Fake, MONDAY_8AM};
    use crate::keep::LOCKED_FILE;
    use clock::record::Alarm;
    use serde_json::json;

    fn setup(dir: &std::path::Path, phone: &Fake, days: bool) -> Clock {
        let mut c = Clock::open(phone, Some(dir));
        let mut a = Alarm::new(phone.now());
        a.hour = 8;
        a.minute = 30;
        if days {
            a.days = (1..=7).collect();
        }
        c.put_alarm(phone, "a", a);
        replan(phone, &mut c);
        c
    }

    #[test]
    fn snooze_follows_the_engine_and_plans_again() {
        let dir = tempfile::tempdir().unwrap();
        let phone = Fake::new();
        let mut c = setup(dir.path(), &phone, true);
        c.settings.set("snooze_shorter", &json!(true)).unwrap();
        c.settings.set("snooze_limit", &json!(2)).unwrap();
        phone.now.set(MONDAY_8AM + 30 * 60_000);
        handle(&phone, &mut c, &Event::Fired { id: "a".into() });
        let before = phone.plan_count();
        handle(&phone, &mut c, &Event::Snooze { id: "a".into() });
        assert_eq!(phone.plan_count(), before + 1, "a snooze plans again");
        let plan = phone.last_plan();
        let s = plan.iter().find(|r| r.id == "a#snooze").unwrap();
        assert_eq!(s.at - phone.now(), 10 * 60_000);
        // the second snooze is a quarter shorter, and the last
        phone.now.set(s.at);
        handle(
            &phone,
            &mut c,
            &Event::Fired {
                id: "a#snooze".into(),
            },
        );
        handle(
            &phone,
            &mut c,
            &Event::Snooze {
                id: "a#snooze".into(),
            },
        );
        let plan = phone.last_plan();
        let s2 = plan.iter().find(|r| r.id == "a#snooze").unwrap();
        assert_eq!(s2.at - phone.now(), 8 * 60_000);
        assert_eq!(s2.snooze, "", "no snoozes left on the next ring");
        // stop: the snooze is gone, tomorrow's ring stays
        handle(
            &phone,
            &mut c,
            &Event::Stop {
                id: "a#snooze".into(),
            },
        );
        let plan = phone.last_plan();
        assert!(plan.iter().all(|r| r.id != "a#snooze"));
        assert!(plan.iter().any(|r| r.id == "a"));
        assert!(c.state.snoozes.is_empty());
    }

    #[test]
    fn a_one_off_turns_off_when_it_rings_and_isnt_planned_again() {
        let dir = tempfile::tempdir().unwrap();
        let phone = Fake::new();
        let mut c = setup(dir.path(), &phone, false);
        assert_eq!(phone.last_plan().len(), 1);
        phone.now.set(MONDAY_8AM + 30 * 60_000);
        handle(&phone, &mut c, &Event::Fired { id: "a".into() });
        assert!(!c.alarm("a").unwrap().on);
        assert!(phone.last_plan().is_empty());
        handle(&phone, &mut c, &Event::Snooze { id: "a".into() });
        assert_eq!(
            phone.last_plan().len(),
            1,
            "a snoozed one-off still rings again"
        );
        handle(&phone, &mut c, &Event::Stop { id: "a".into() });
        assert!(phone.last_plan().is_empty());
    }

    #[test]
    fn timed_out_snoozes_until_none_are_left() {
        let dir = tempfile::tempdir().unwrap();
        let phone = Fake::new();
        let mut c = setup(dir.path(), &phone, true);
        c.settings.set("snooze_limit", &json!(1)).unwrap();
        handle(&phone, &mut c, &Event::Fired { id: "a".into() });
        handle(&phone, &mut c, &Event::TimedOut { id: "a".into() });
        assert!(phone.last_plan().iter().any(|r| r.id == "a#snooze"));
        handle(
            &phone,
            &mut c,
            &Event::Fired {
                id: "a#snooze".into(),
            },
        );
        handle(
            &phone,
            &mut c,
            &Event::TimedOut {
                id: "a#snooze".into(),
            },
        );
        assert!(phone.last_plan().iter().all(|r| r.id != "a#snooze"));
    }

    #[test]
    fn missed_sets_the_note_and_the_notification() {
        let dir = tempfile::tempdir().unwrap();
        let phone = Fake::new();
        let mut c = setup(dir.path(), &phone, true);
        let at = MONDAY_8AM - 2 * 3_600_000;
        handle(&phone, &mut c, &Event::Missed { id: "a".into(), at });
        assert_eq!(c.state.missed, Some(("a".into(), at)));
        let notes = phone.notes.borrow();
        assert_eq!(notes[0].channel, "missed");
        assert_eq!(
            notes[0].text,
            "Alarm at 6:00 am didn't ring: the phone was off or restarting."
        );
    }

    #[test]
    fn volume_flip_and_shake_follow_settings() {
        let dir = tempfile::tempdir().unwrap();
        let phone = Fake::new();
        let mut c = setup(dir.path(), &phone, true);
        handle(
            &phone,
            &mut c,
            &Event::VolumeKey {
                id: "a".into(),
                up: true,
            },
        );
        assert_eq!(phone.stopped.get(), 1);
        assert!(
            c.state.snoozes.get("a").is_some_and(|s| s.until > 0),
            "volume snoozes by default"
        );
        c.settings.set("volume_buttons", &json!("volume")).unwrap();
        let n = phone.plan_count();
        handle(
            &phone,
            &mut c,
            &Event::VolumeKey {
                id: "a".into(),
                up: true,
            },
        );
        assert_eq!(
            phone.plan_count(),
            n,
            "Change the volume does nothing to the ring"
        );
        assert_eq!(
            phone.volume_steps.get(),
            1,
            "but turns the volume up a step"
        );
        // flip to stop, with Prove you're awake: it snoozes instead
        c.settings.set("flip", &json!("stop")).unwrap();
        c.settings.set("challenge", &json!("type")).unwrap();
        c.state.snoozes.clear();
        handle(&phone, &mut c, &Event::Flipped { id: "a".into() });
        assert!(c.state.snoozes.contains_key("a"));
        c.settings.set("challenge", &json!("off")).unwrap();
        handle(&phone, &mut c, &Event::Flipped { id: "a".into() });
        assert!(!c.state.snoozes.contains_key("a"));
        // one shake isn't enough
        c.settings.set("shake", &json!("snooze")).unwrap();
        handle(
            &phone,
            &mut c,
            &Event::Shaken {
                id: "a".into(),
                count: 1,
            },
        );
        assert!(!c.state.snoozes.contains_key("a"));
        handle(
            &phone,
            &mut c,
            &Event::Shaken {
                id: "a".into(),
                count: 2,
            },
        );
        assert!(c.state.snoozes.contains_key("a"));
    }

    #[test]
    fn before_the_first_unlock_the_locked_copy_rings() {
        let dir = tempfile::tempdir().unwrap();
        let phone = Fake::new();
        let _ = setup(dir.path(), &phone, false);
        assert!(!phone.file(LOCKED_FILE).is_empty());
        phone.locked.set(true);
        let mut locked = Clock::open(&phone, Some(dir.path()));
        handle(
            &phone,
            &mut locked,
            &Event::Reset {
                why: plenty_shell::alarm::Reset::LockedBoot,
            },
        );
        assert_eq!(phone.last_plan().len(), 1, "set again from the locked copy");
        phone.now.set(MONDAY_8AM + 30 * 60_000);
        handle(&phone, &mut locked, &Event::Fired { id: "a".into() });
        assert!(phone.last_plan().is_empty());
        phone.locked.set(false);
        let c = Clock::open(&phone, Some(dir.path()));
        assert!(
            !c.alarm("a").unwrap().on,
            "off in the real list after unlock"
        );
    }
}
