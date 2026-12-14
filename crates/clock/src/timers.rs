//! Timers (0.20.4's `Timers` and `Intervals`): many at once, named, repeating, +1 min, pause and resume, the
//! typing pad, and the interval timer's work and rest rounds. Running timers are this phone's own and never sync;
//! the list keeps 0.20.4's shape (`plenty_clock_timers` › `list`), so a timer running through the update keeps
//! running.

use serde_json::{json, Value};

use crate::format::hms;
use crate::json::{opt_bool, opt_i64, opt_str};
use crate::words::{fill, w};

/// A timer running or paused. Times are wall-clock ms.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Running {
    /// Its id.
    pub id: String,
    /// Its name, or "".
    pub label: String,
    /// Its whole length (ms), with any minutes added.
    pub total: i64,
    /// When it ends, while running.
    pub ends_at: i64,
    /// What's left, while paused.
    pub left: i64,
    /// Running or paused.
    pub running: bool,
    /// Starts again by itself each time it rings.
    pub repeat: bool,
    /// Its own sound, or "" for Settings'.
    pub sound: String,
    /// How many times a repeating timer has rung.
    pub rounds: i64,
}

/// A running timer ending this long ago without ringing (the phone was off) still rings; older ones just stop.
pub const LATE_MS: i64 = 10 * 60_000;

impl Running {
    /// A timer of `seconds` started at `now_ms`.
    pub fn start(
        id: &str,
        seconds: i64,
        label: &str,
        repeat: bool,
        sound: &str,
        now_ms: i64,
    ) -> Self {
        let ms = seconds.clamp(1, 100 * 3600) * 1000;
        Running {
            id: id.to_string(),
            label: label.to_string(),
            total: ms,
            ends_at: now_ms + ms,
            left: ms,
            running: true,
            repeat,
            sound: crate::record::safe_sound(sound),
            rounds: 0,
        }
    }

    /// The ms left at `now_ms`.
    pub fn left_now(&self, now_ms: i64) -> i64 {
        if self.running {
            (self.ends_at - now_ms).max(0)
        } else {
            self.left
        }
    }

    /// Paused, keeping what's left.
    pub fn pause(&self, now_ms: i64) -> Self {
        Running {
            running: false,
            left: self.left_now(now_ms),
            ..self.clone()
        }
    }

    /// Going again from what was left.
    pub fn resume(&self, now_ms: i64) -> Self {
        Running {
            running: true,
            ends_at: now_ms + self.left,
            ..self.clone()
        }
    }

    /// +1 min.
    pub fn add_minute(&self, now_ms: i64) -> Self {
        if self.running {
            Running {
                ends_at: self.ends_at.max(now_ms) + 60_000,
                total: self.total + 60_000,
                ..self.clone()
            }
        } else {
            Running {
                left: self.left + 60_000,
                total: self.total + 60_000,
                ..self.clone()
            }
        }
    }

    /// Back to the start, paused.
    pub fn reset(&self) -> Self {
        Running {
            running: false,
            left: self.total,
            ..self.clone()
        }
    }

    /// Rang: kept on the list, stopped at 0, so it can be started again.
    pub fn finished(&self) -> Self {
        Running {
            running: false,
            left: 0,
            ..self.clone()
        }
    }

    /// A repeating timer rang: its next round starts now.
    pub fn again(&self, now_ms: i64) -> Self {
        Running {
            running: true,
            ends_at: now_ms + self.total,
            left: self.total,
            rounds: self.rounds + 1,
            ..self.clone()
        }
    }

    /// When it should ring, if it's running: its end, or now if that went by.
    pub fn ring_at(&self, now_ms: i64) -> Option<i64> {
        self.running.then(|| self.ends_at.max(now_ms))
    }

    /// Ended long enough ago that it just stops instead of ringing.
    pub fn is_stale(&self, now_ms: i64) -> bool {
        self.running && self.ends_at <= now_ms - LATE_MS
    }

    /// The card's line: "Ends at 6:30 pm" or "Paused", and "Repeats · round 2" for a repeating one.
    pub fn status_words(&self, ends_at_text: &str) -> String {
        let mut s = if self.running {
            fill("clk_ends_at", &[ends_at_text])
        } else {
            w("clk_paused")
        };
        if self.repeat {
            s.push('\n');
            s.push_str(&fill(
                "clk_repeats_round",
                &[&(self.rounds + 1).to_string()],
            ));
        }
        s
    }

    /// For a screen reader: "06:59 left".
    pub fn left_words(&self, now_ms: i64) -> String {
        fill("clk_time_left", &[&hms(self.left_now(now_ms))])
    }

    /// 0.20.4's JSON for one timer.
    pub fn to_json(&self) -> Value {
        json!({
            "id": self.id, "label": self.label, "total": self.total, "endsAt": self.ends_at, "left": self.left,
            "running": self.running, "repeat": self.repeat, "sound": self.sound, "rounds": self.rounds
        })
    }

    /// One timer from 0.20.4's JSON (`None` without an id or a length).
    pub fn from_json(v: &Value) -> Option<Self> {
        let o = v.as_object()?;
        let id = opt_str(o, "id").filter(|s| !s.is_empty())?;
        Some(Running {
            id,
            label: opt_str(o, "label").unwrap_or_default(),
            total: opt_i64(o, "total")?.max(0),
            ends_at: opt_i64(o, "endsAt").unwrap_or(0),
            left: opt_i64(o, "left").unwrap_or(0).max(0),
            running: opt_bool(o, "running").unwrap_or(false),
            repeat: opt_bool(o, "repeat").unwrap_or(false),
            sound: crate::record::safe_sound(&opt_str(o, "sound").unwrap_or_default()),
            rounds: opt_i64(o, "rounds").unwrap_or(0).max(0),
        })
    }
}

/// The running timers from 0.20.4's `list` text (bad ones are left out; nonsense gives none).
pub fn list_from_text(text: &str) -> Vec<Running> {
    serde_json::from_str::<Value>(text)
        .ok()
        .and_then(|v| v.as_array().cloned())
        .map(|a| a.iter().filter_map(Running::from_json).collect())
        .unwrap_or_default()
}

/// The running timers as 0.20.4's `list` text.
pub fn list_to_text(list: &[Running]) -> String {
    Value::Array(list.iter().map(Running::to_json).collect()).to_string()
}

/// Stops the ones that ended long ago without ringing (at 0, so they don't count "running" at 0 for ever).
pub fn stop_stale(list: &[Running], now_ms: i64) -> Vec<Running> {
    list.iter()
        .map(|t| {
            if t.is_stale(now_ms) {
                t.finished()
            } else {
                t.clone()
            }
        })
        .collect()
}

/// The typing pad: a key ("0" to "9", "00", or "⌫" to delete) on what's typed so far (up to six digits, no
/// leading zeros).
pub fn type_key(typed: &str, key: &str) -> String {
    if key == "\u{232B}" {
        let mut s = typed.to_string();
        s.pop();
        return s;
    }
    if !key.bytes().all(|b| b.is_ascii_digit()) {
        return typed.to_string();
    }
    format!("{typed}{key}")
        .trim_start_matches('0')
        .chars()
        .take(6)
        .collect()
}

fn padded(typed: &str) -> String {
    let digits: String = typed.chars().filter(char::is_ascii_digit).collect();
    let last: String = digits
        .chars()
        .rev()
        .take(6)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    format!("{last:0>6}")
}

/// What's typed in seconds: "1030" is 10 min 30 s; "13000" is 1 h 30 min.
pub fn typed_seconds(typed: &str) -> i64 {
    let d = padded(typed);
    let part =
        |r: std::ops::Range<usize>| d.get(r).and_then(|s| s.parse::<i64>().ok()).unwrap_or(0);
    part(0..2) * 3600 + part(2..4) * 60 + part(4..6)
}

/// The display: "00h 10m 00s".
pub fn typed_display(typed: &str) -> String {
    let d = padded(typed);
    format!(
        "{}h {}m {}s",
        d.get(0..2).unwrap_or("00"),
        d.get(2..4).unwrap_or("00"),
        d.get(4..6).unwrap_or("00")
    )
}

/// The interval timer's defaults: 40 s work, 20 s rest, 8 rounds.
pub const INTERVAL_DEFAULTS: (i64, i64, i64) = (40, 20, 8);

/// Where the interval timer is up to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Phase {
    /// The round, from 1.
    pub round: i64,
    /// Working (else resting).
    pub work: bool,
    /// ms left in this part.
    pub left_ms: i64,
    /// All done.
    pub done: bool,
}

impl Phase {
    /// "Work · round 2 of 8", "Rest · round 2 of 8", or "All done. Well done!".
    pub fn words(&self, rounds: i64) -> String {
        if self.done {
            return w("clk_intervals_done");
        }
        fill(
            if self.work {
                "clk_interval_work_round"
            } else {
                "clk_interval_rest_round"
            },
            &[&self.round.to_string(), &rounds.to_string()],
        )
    }

    /// Beeps for a change from `before` to this: one for go, two for rest, three at the end; none for no change.
    pub fn beeps(&self, before: &Phase) -> u8 {
        if before.work == self.work && before.round == self.round && !self.done {
            0
        } else if self.done {
            3
        } else if self.work {
            1
        } else {
            2
        }
    }
}

/// The interval timer's settings in their ranges (work 5 s to 1 h, rest 0 to 1 h, rounds 1 to 99).
pub fn interval_settings(work: i64, rest: i64, rounds: i64) -> (i64, i64, i64) {
    (
        work.clamp(5, 3600),
        rest.clamp(0, 3600),
        rounds.clamp(1, 99),
    )
}

/// The whole interval workout, in seconds (no rest after the last round).
pub fn interval_total(work: i64, rest: i64, rounds: i64) -> i64 {
    let (work, rest, rounds) = interval_settings(work, rest, rounds);
    rounds * work + (rounds - 1) * rest
}

/// "8:40 altogether".
pub fn interval_total_words(work: i64, rest: i64, rounds: i64) -> String {
    fill(
        "clk_intervals_total",
        &[&hms(interval_total(work, rest, rounds) * 1000)],
    )
}

/// The part it's in, `elapsed` ms after the start.
pub fn phase(work: i64, rest: i64, rounds: i64, elapsed: i64) -> Phase {
    let (work, rest, rounds) = interval_settings(work, rest, rounds);
    let w = work * 1000;
    let r = rest * 1000;
    let cycle = w + r;
    let total = rounds * w + (rounds - 1).max(0) * r;
    let elapsed = elapsed.max(0);
    if elapsed >= total {
        return Phase {
            round: rounds,
            work: false,
            left_ms: 0,
            done: true,
        };
    }
    let round = elapsed / cycle;
    let in_cycle = elapsed % cycle;
    if in_cycle < w {
        Phase {
            round: round + 1,
            work: true,
            left_ms: w - in_cycle,
            done: false,
        }
    } else {
        Phase {
            round: round + 1,
            work: false,
            left_ms: cycle - in_cycle,
            done: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_timer_runs_pauses_and_resumes() {
        let t = Running::start("a", 420, "Eggs", false, "", 1_000);
        assert_eq!(t.left_now(1_000), 420_000);
        assert_eq!(t.left_now(61_000), 360_000);
        let p = t.pause(61_000);
        assert!(!p.running);
        assert_eq!(p.left_now(999_999), 360_000);
        let r = p.resume(100_000);
        assert_eq!(r.ends_at, 460_000);
        assert_eq!(r.left_now(460_000), 0);
        assert_eq!(r.left_now(500_000), 0);
        assert_eq!(r.reset().left, 420_000);
        assert_eq!(r.finished().left, 0);
        assert_eq!(r.ring_at(0), Some(460_000));
        assert_eq!(r.ring_at(500_000), Some(500_000));
        assert_eq!(p.ring_at(0), None);
    }

    #[test]
    fn plus_one_minute() {
        let t = Running::start("a", 60, "", false, "", 0);
        let more = t.add_minute(30_000);
        assert_eq!((more.ends_at, more.total), (120_000, 120_000));
        // already ended: a minute from now
        let late = t.add_minute(90_000);
        assert_eq!(late.ends_at, 150_000);
        let paused = t.pause(30_000).add_minute(40_000);
        assert_eq!((paused.left, paused.total), (90_000, 120_000));
    }

    #[test]
    fn repeating_timers() {
        let t = Running::start("a", 60, "Stretch", true, "", 0);
        let again = t.again(60_000);
        assert_eq!(
            (again.ends_at, again.rounds, again.running),
            (120_000, 1, true)
        );
        assert_eq!(
            again.status_words("6:30 pm"),
            "Ends at 6:30 pm\nRepeats · round 2"
        );
        assert_eq!(t.pause(0).status_words(""), "Paused\nRepeats · round 1");
        assert_eq!(
            Running::start("b", 60, "", false, "", 0).status_words("7:00 am"),
            "Ends at 7:00 am"
        );
        assert_eq!(t.left_words(1_000), "00:59 left");
    }

    #[test]
    fn many_timers_through_0_20_4s_list() {
        let a = Running::start("a", 60, "Tea", false, "content://bell", 5);
        let b = Running::start("b", 600, "", true, "https://nope", 5).pause(100);
        let text = list_to_text(&[a.clone(), b.clone()]);
        assert_eq!(list_from_text(&text), vec![a, b]);
        let old = r#"[{"id":"x","label":"Pasta","total":600000,"endsAt":5,"left":600000,"running":true,"repeat":false,"sound":"","rounds":0},{"label":"no id","total":1}]"#;
        let got = list_from_text(old);
        assert_eq!(got.len(), 1);
        assert_eq!(got.first().map(|t| t.label.as_str()), Some("Pasta"));
        assert!(list_from_text("not json").is_empty());
        assert!(list_from_text("{}").is_empty());
    }

    #[test]
    fn stale_timers_stop() {
        let t = Running::start("a", 60, "", false, "", 0);
        assert!(!t.is_stale(60_000 + LATE_MS - 1));
        assert!(t.is_stale(60_000 + LATE_MS));
        let after = stop_stale(&[t], 60_000 + LATE_MS);
        assert_eq!(after.first().map(|t| (t.running, t.left)), Some((false, 0)));
    }

    #[test]
    fn typing_a_time() {
        let mut s = String::new();
        for k in ["0", "1", "0", "3", "0"] {
            s = type_key(&s, k);
        }
        assert_eq!(s, "1030");
        assert_eq!(typed_seconds(&s), 630);
        assert_eq!(typed_display(&s), "00h 10m 30s");
        assert_eq!(typed_display(""), "00h 00m 00s");
        s = type_key(&s, "00");
        assert_eq!(typed_seconds(&s), 10 * 3600 + 30 * 60);
        s = type_key(&s, "9");
        assert_eq!(s.len(), 6);
        assert_eq!(type_key("12", "\u{232B}"), "1");
        assert_eq!(type_key("", "\u{232B}"), "");
        assert_eq!(type_key("12", "x"), "12");
        assert_eq!(typed_seconds("999999"), 99 * 3600 + 99 * 60 + 99);
    }

    #[test]
    fn interval_phases() {
        // 40 s work, 20 s rest, 3 rounds: 40+20+40+20+40 = 160 s
        let p = |e| phase(40, 20, 3, e);
        assert_eq!(
            p(0),
            Phase {
                round: 1,
                work: true,
                left_ms: 40_000,
                done: false
            }
        );
        assert_eq!(
            p(40_000),
            Phase {
                round: 1,
                work: false,
                left_ms: 20_000,
                done: false
            }
        );
        assert_eq!(
            p(60_000),
            Phase {
                round: 2,
                work: true,
                left_ms: 40_000,
                done: false
            }
        );
        assert_eq!(
            p(159_000),
            Phase {
                round: 3,
                work: true,
                left_ms: 1_000,
                done: false
            }
        );
        assert!(p(160_000).done);
        assert_eq!(p(-5).round, 1);
        assert_eq!(interval_total(40, 20, 8), 460);
        assert_eq!(interval_total_words(40, 20, 8), "07:40 altogether");
        assert_eq!(INTERVAL_DEFAULTS, (40, 20, 8));
        assert_eq!(p(0).words(3), "Work · round 1 of 3");
        assert_eq!(p(40_000).words(3), "Rest · round 1 of 3");
        assert_eq!(p(160_000).words(3), "All done. Well done!");
        assert_eq!(p(40_000).beeps(&p(39_000)), 2);
        assert_eq!(p(60_000).beeps(&p(59_000)), 1);
        assert_eq!(p(160_000).beeps(&p(159_000)), 3);
        assert_eq!(p(10_000).beeps(&p(0)), 0);
        // no rest at all
        assert_eq!(
            phase(30, 0, 2, 30_000),
            Phase {
                round: 2,
                work: true,
                left_ms: 30_000,
                done: false
            }
        );
        assert_eq!(interval_settings(1, -1, 500), (5, 0, 99));
    }
}
