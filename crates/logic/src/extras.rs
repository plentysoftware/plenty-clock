//! What comes before and after alarms, each a quiet wake-up through the shell (`alarm::plan_due`), worked out with
//! the rings in [`crate::plan::replan`]:
//!
//! - **Upcoming alarm** (`upcoming:<id>`): Settings' `upcoming` minutes before (2 h), a quiet notice with "Turn off
//!   this time" (a one-off turns off; a repeating one skips just that ring).
//! - **Bedtime reminder** (`bedtime:<id>`): wake-up alarms with it on, their sleep goal and `bedtime_lead` before.
//! - **The weather early** (`early:<id>`): 20 minutes before a wake-up alarm with the morning read-out, so the
//!   read-out's weather is ready (a background job on a network).
//! - **Are you awake?** (`awake:<id>`, then `again:<id>`): after an alarm is stopped, Settings' `awake_minutes`
//!   later Clock asks (a full-screen notice); with no answer within a minute, it rings again. At most 3 times.

use clock::schedule::{bedtime_reminder_at, early_at, turn_off_this_time, upcoming_at};
use plenty_shell::alarm::Due;

use crate::keep::Clock;
use crate::phone::{Note, Phone};
use crate::plan::{next_of, tz};
use crate::{fill, w};

/// The "Are you awake?" notice's number (0.20.4's).
pub const AWAKE_NOTE: i32 = 7250;
/// How long "Are you awake?" waits for an answer.
pub const ANSWER_MS: i64 = 60_000;
/// The most times it asks after one alarm.
pub const AWAKE_MOST: i64 = 3;

/// A notice's number for an alarm (0.20.4's: a base, then a number from the id).
pub fn note_id(id: &str, kind: i32) -> i32 {
    let h = id
        .bytes()
        .fold(0u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b)));
    7300 + kind * 1000 + i32::try_from(h & 0x3FF).unwrap_or(0)
}

/// Every quiet wake-up now.
pub fn dues(phone: &dyn Phone, clock: &Clock) -> Vec<Due> {
    let now = phone.now();
    let s = &clock.settings;
    let mut out = Vec::new();
    if clock.has_store() {
        for (id, a) in clock.alarms() {
            let Some(ring) = next_of(phone, clock, a) else {
                continue;
            };
            if let Some(at) = upcoming_at(ring, s.int("upcoming")).filter(|t| *t > now) {
                out.push(Due::new(&format!("upcoming:{id}"), at));
            }
            if let Some(at) =
                bedtime_reminder_at(a, ring, s.int("bedtime_lead")).filter(|t| *t > now)
            {
                out.push(Due::new(&format!("bedtime:{id}"), at));
            }
            if let Some(at) = crate::ha::lights_at(s, a, ring).filter(|t| *t > now) {
                out.push(Due::new(&format!("lights:{id}"), at));
            }
            let readout = clock::readout::wanted(&a.readout, a.is_wake(), s.bool("readout"));
            if let Some(at) =
                early_at(ring, false, 0, readout && s.bool("readout_weather")).filter(|t| *t > now)
            {
                out.push(Due::new(&format!("early:{id}"), at));
            }
        }
    }
    for (id, at) in &clock.state.awake {
        out.push(Due::new(&format!("awake:{id}"), *at));
    }
    for (id, at) in &clock.state.awake_again {
        out.push(Due::new(&format!("again:{id}"), *at));
    }
    out
}

/// A quiet wake-up came. True when something changed that needs the rings planned again.
pub fn due(phone: &dyn Phone, clock: &mut Clock, due_id: &str) -> bool {
    let Some((kind, id)) = due_id.split_once(':') else {
        return false;
    };
    match kind {
        "upcoming" => {
            upcoming(phone, clock, id);
            false
        }
        "bedtime" => {
            bedtime(phone, clock, id);
            false
        }
        "early" => {
            phone.run_job(crate::readout::WEATHER_JOB);
            false
        }
        "lights" => {
            // Home Assistant's wake-up lights: a background job on a network, never waited on
            phone.run_job(&format!("{}lights:{id}", crate::ha::JOB));
            false
        }
        "awake" => {
            ask(phone, clock, id);
            true
        }
        "again" => {
            clock.state.awake_again.remove(id);
            phone.cancel_note(AWAKE_NOTE);
            if let Some(a) = clock.alarm(id).cloned() {
                let ring = crate::plan::ring_for(
                    &format!("{id}{}", crate::plan::AGAIN_SUFFIX),
                    &a,
                    phone.now(),
                    clock,
                    clock.state.snoozes.get(id).map_or(0, |s| s.done),
                );
                phone.ring_now(&ring);
            }
            true
        }
        _ => false,
    }
}

fn upcoming(phone: &dyn Phone, clock: &Clock, id: &str) {
    let Some(a) = clock.alarm(id) else { return };
    let Some(ring) = next_of(phone, clock, a) else {
        return;
    };
    let now = phone.now();
    // only for the ring it was set for (moved or turned off since: nothing)
    if ring - now > (clock.settings.int("upcoming") + 5) * 60_000 {
        return;
    }
    let time = time_at(ring, phone, clock);
    let name = if a.label.trim().is_empty() {
        w("clk_alarm")
    } else {
        a.label.trim().to_string()
    };
    phone.notify(&Note {
        id: note_id(id, 0),
        channel: "upcoming".into(),
        title: fill("clk_upcoming_title", &[&time]),
        text: name,
        actions: vec![(format!("off:{id}"), w("clk_turn_off_this_time"))],
        open: "alarms".into(),
        timeout_ms: (ring - now).max(60_000),
        silent: true,
        ..Note::default()
    });
}

fn time_at(at: i64, phone: &dyn Phone, clock: &Clock) -> String {
    let z = jiff::Timestamp::from_millisecond(at)
        .unwrap_or(jiff::Timestamp::UNIX_EPOCH)
        .to_zoned(tz(phone));
    clock::format::time_text(z.hour(), z.minute(), clock.state.h24)
}

fn bedtime(phone: &dyn Phone, clock: &Clock, id: &str) {
    let Some(a) = clock.alarm(id) else { return };
    let Some(ring) = next_of(phone, clock, a) else {
        return;
    };
    let bed = ring - a.sleep_minutes * 60_000;
    let now = phone.now();
    phone.notify(&Note {
        id: note_id(id, 1),
        channel: "bedtime".into(),
        title: fill("clk_bedtime_title", &[&time_at(bed, phone, clock)]),
        text: fill(
            "clk_bedtime_text",
            &[
                &clock::format::hours_text(a.sleep_minutes),
                &time_at(ring, phone, clock),
            ],
        ),
        open: "alarms".into(),
        timeout_ms: (bed - now + 3_600_000).max(60_000),
        ..Note::default()
    });
}

/// "Turn off this time" on the upcoming notice. Gives what to say.
pub fn turn_off(phone: &dyn Phone, clock: &mut Clock, id: &str) {
    phone.cancel_note(note_id(id, 0));
    let Some(a) = clock.alarm(id).cloned() else {
        return;
    };
    let Some(ring) = next_of(phone, clock, &a) else {
        return;
    };
    clock.put_alarm(phone, id, turn_off_this_time(&a, ring));
    clock.state.snoozes.remove(id);
    crate::plan::replan(phone, clock);
}

/// Whether "Are you awake?" is wanted for this alarm: its own choice, else Settings'.
pub fn awake_wanted(clock: &Clock, id: &str) -> bool {
    match clock.alarm(id).map(|a| a.awake.as_str()) {
        Some("on") => true,
        Some("off") => false,
        Some(_) => clock.settings.bool("awake_check"),
        None => false,
    }
}

/// An alarm was stopped (not snoozed): "Are you awake?" in a few minutes, if wanted (and not asked 3 times), and
/// the morning read-out. Only once the phone has been unlocked since it started (0.20.4's rule).
pub fn after_stop(phone: &dyn Phone, clock: &mut Clock, id: &str, again: bool) {
    if !phone.unlocked() {
        return;
    }
    let asked = if again {
        clock.state.awake_count.get(id).copied().unwrap_or(0)
    } else {
        0
    };
    clock.state.awake.remove(id);
    clock.state.awake_again.remove(id);
    if awake_wanted(clock, id) && asked < AWAKE_MOST {
        let mins = clock.settings.int("awake_minutes").clamp(1, 30);
        clock
            .state
            .awake
            .insert(id.to_string(), phone.now() + mins * 60_000);
        clock.state.awake_count.insert(id.to_string(), asked + 1);
    } else {
        clock.state.awake_count.remove(id);
    }
    let wanted = clock.alarm(id).is_some_and(|a| {
        clock::readout::wanted(&a.readout, a.is_wake(), clock.settings.bool("readout"))
    });
    if wanted && !again {
        phone.run_job(crate::readout::READOUT_JOB);
    }
}

fn ask(phone: &dyn Phone, clock: &mut Clock, id: &str) {
    clock.state.awake.remove(id);
    let Some(a) = clock.alarm(id) else { return };
    let name = if a.label.trim().is_empty() {
        w("clk_alarm")
    } else {
        a.label.trim().to_string()
    };
    phone.notify(&Note {
        id: AWAKE_NOTE,
        channel: "ringing".into(),
        title: w("clk_awake_title"),
        text: fill("clk_awake_text", &[&name]),
        actions: vec![(format!("awake:{id}"), w("clk_im_awake"))],
        open: "awake".into(),
        timeout_ms: ANSWER_MS,
        full_screen: true,
        ..Note::default()
    });
    clock
        .state
        .awake_again
        .insert(id.to_string(), phone.now() + ANSWER_MS);
    // a short beep so the question is noticed (0.20.4's soft beep), through the shell's beeps; never over the
    // interval timer's own
    if crate::timers::interval(phone).is_none() {
        let now = phone.now();
        phone.beeps_start(&plenty_shell::beeps::Beeps {
            channel: "intervals".into(),
            title: w("clk_awake_title"),
            stop: w("clk_stop"),
            open: "awake".into(),
            steps: vec![plenty_shell::beeps::Step {
                at: now + 200,
                beeps: 1,
                text: fill("clk_awake_text", &[&name]),
                until: 0,
            }],
        });
    }
}

/// "I'm awake": no ringing again, no more asking for this alarm.
pub fn awake_yes(phone: &dyn Phone, clock: &mut Clock, id: &str) {
    clock.state.awake_again.remove(id);
    clock.state.awake.remove(id);
    clock.state.awake_count.remove(id);
    phone.cancel_note(AWAKE_NOTE);
    crate::plan::replan(phone, clock);
}

/// Who's waiting for an answer to "Are you awake?" now, and how long is left (ms).
pub fn awaiting(phone: &dyn Phone, clock: &Clock) -> Option<(String, i64)> {
    let now = phone.now();
    clock
        .state
        .awake_again
        .iter()
        .find(|(_, at)| **at > now)
        .map(|(id, at)| (id.clone(), at - now))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::{Fake, MONDAY_8AM};
    use crate::plan::replan;
    use clock::record::Alarm;
    use serde_json::json;

    fn setup(phone: &Fake, dir: &std::path::Path) -> Clock {
        let mut c = Clock::open(phone, Some(dir));
        let mut a = Alarm::new(phone.now());
        a.hour = 12;
        a.minute = 0;
        a.days = (1..=7).collect();
        a.kind = clock::record::WAKE.into();
        a.sleep_minutes = 480;
        a.bedtime = true;
        a.label = "Work".into();
        c.put_alarm(phone, "a", a);
        replan(phone, &mut c);
        c
    }

    #[test]
    fn notices_come_before_the_ring() {
        let dir = tempfile::tempdir().unwrap();
        let phone = Fake::new();
        let mut c = setup(&phone, dir.path());
        let dues = phone.dues.borrow().clone();
        // noon, 2 h before: 10 am
        let up = dues.iter().find(|d| d.id == "upcoming:a").unwrap();
        assert_eq!(up.at, MONDAY_8AM + 2 * 3_600_000);
        // the bedtime reminder for today's ring (3:30 am) went by already
        assert!(dues.iter().all(|d| d.id != "bedtime:a"));
        phone.now.set(up.at);
        due(&phone, &mut c, "upcoming:a");
        let n = phone.notes.borrow().last().cloned().unwrap();
        assert_eq!(n.title, "Alarm at 12:00 pm");
        assert_eq!(n.actions[0].0, "off:a");
        // Turn off this time: today's ring is skipped, tomorrow's stays
        turn_off(&phone, &mut c, "a");
        let ring = phone.last_plan().into_iter().find(|r| r.id == "a").unwrap();
        assert_eq!(ring.at, MONDAY_8AM + 28 * 3_600_000);
        assert!(phone.notes.borrow().iter().all(|n| n.id != note_id("a", 0)));
        // now tomorrow's bedtime reminder is set: noon less 8 h and 30 min
        let bed = phone
            .dues
            .borrow()
            .iter()
            .find(|d| d.id == "bedtime:a")
            .cloned()
            .unwrap();
        assert_eq!(bed.at, MONDAY_8AM + 28 * 3_600_000 - 510 * 60_000);
        phone.now.set(bed.at);
        due(&phone, &mut c, "bedtime:a");
        let n = phone.notes.borrow().last().cloned().unwrap();
        assert_eq!(n.title, "Bedtime at 4:00 am");
    }

    #[test]
    fn are_you_awake_asks_then_rings_again() {
        let dir = tempfile::tempdir().unwrap();
        let phone = Fake::new();
        let mut c = setup(&phone, dir.path());
        c.settings.set("awake_check", &json!(true)).unwrap();
        c.settings.set("awake_minutes", &json!(3)).unwrap();
        after_stop(&phone, &mut c, "a", false);
        replan(&phone, &mut c);
        let d = phone
            .dues
            .borrow()
            .iter()
            .find(|d| d.id == "awake:a")
            .cloned()
            .unwrap();
        assert_eq!(d.at, MONDAY_8AM + 3 * 60_000);
        phone.now.set(d.at);
        assert!(due(&phone, &mut c, "awake:a"));
        let n = phone.notes.borrow().last().cloned().unwrap();
        assert!(n.full_screen && n.id == AWAKE_NOTE);
        // its own short beep
        assert_eq!(
            phone.beeps.borrow().as_ref().map(|b| b.steps.len()),
            Some(1)
        );
        assert_eq!(awaiting(&phone, &c).map(|(i, _)| i), Some("a".to_string()));
        phone.now.set(d.at + ANSWER_MS);
        due(&phone, &mut c, "again:a");
        let r = phone.rung.borrow().last().cloned().unwrap();
        assert_eq!(r.id, "a#again");
        // "I'm awake" from the next ask stops it all
        after_stop(&phone, &mut c, "a", true);
        assert!(c.state.awake.contains_key("a"));
        awake_yes(&phone, &mut c, "a");
        assert!(c.state.awake.is_empty() && c.state.awake_again.is_empty());
    }

    #[test]
    fn are_you_awake_asks_at_most_three_times() {
        let dir = tempfile::tempdir().unwrap();
        let phone = Fake::new();
        let mut c = setup(&phone, dir.path());
        c.settings.set("awake_check", &json!(true)).unwrap();
        after_stop(&phone, &mut c, "a", false);
        for _ in 0..5 {
            if let Some(at) = c.state.awake.get("a").copied() {
                phone.now.set(at);
                due(&phone, &mut c, "awake:a");
                due(&phone, &mut c, "again:a");
                after_stop(&phone, &mut c, "a", true);
            }
        }
        assert_eq!(phone.rung.borrow().len(), 3);
    }
}
