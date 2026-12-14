//! The app's own ringing screen (handover §5.3), shown once the phone has been unlocked since it started (before
//! that the shell's plain screen rings): "Alarm" or "Timer", the time very big, the label and the date; Snooze (or
//! "No snoozes left"), or "+1 min" / "Keep going" for a timer; Slide to stop (or Tap, by Settings); Prove you're
//! awake in the slider's place when it's set.

use clock::challenge::{for_alarm, matches, pick, shakes_needed};
use jiff::Timestamp;

use crate::keep::Clock;
use crate::phone::Phone;
use crate::plan::{alarm_id, tz};
use crate::timers::timer_of;
use crate::world::{long_date, split_time};
use crate::{fill, w};

/// What the ringing screen shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RingView {
    /// The ring's id.
    pub id: String,
    /// "Alarm" or "Timer".
    pub kind: String,
    /// "6:00".
    pub time: String,
    /// "am".
    pub half: String,
    /// The label ("Work", "Eggs"), or the kind of alarm.
    pub label: String,
    /// "Tuesday 15 December".
    pub date: String,
    /// The easy button: "Snooze 10 min", "+1 min" or "Keep going"; empty with no snoozes left.
    pub more: String,
    /// "No snoozes left" in its place.
    pub no_more: String,
    /// The stop button's words ("Slide to stop", "Stop", "Stop repeating").
    pub stop: String,
    /// Stop is a slide (else a tap).
    pub slide: bool,
    /// Prove you're awake: "off", "type" or "shake".
    pub challenge: String,
    /// Shakes needed.
    pub shakes: i64,
    /// Big words and buttons.
    pub big: bool,
}

/// The ringing screen for the ring `ring_id`, at now.
pub fn view(phone: &dyn Phone, clock: &Clock, ring_id: &str) -> RingView {
    let z = Timestamp::from_millisecond(phone.now())
        .unwrap_or(Timestamp::UNIX_EPOCH)
        .to_zoned(tz(phone));
    let (time, half) = split_time(&clock::format::time_text(
        z.hour(),
        z.minute(),
        clock.state.h24,
    ));
    let s = &clock.settings;
    let base = RingView {
        id: ring_id.to_string(),
        kind: w("clk_alarm"),
        time,
        half,
        label: String::new(),
        date: long_date(z.date()),
        more: String::new(),
        no_more: String::new(),
        stop: w("clk_stop"),
        slide: false,
        challenge: "off".into(),
        shakes: shakes_needed(s.int("shakes")),
        big: s.bool("big_ringing"),
    };
    if let Some(t) = timer_of(ring_id) {
        let running = crate::timers::load(phone).into_iter().find(|x| x.id == t);
        let repeat = running.as_ref().is_some_and(|x| x.repeat);
        return RingView {
            kind: w("clk_timer"),
            label: running
                .map(|x| x.label)
                .filter(|l| !l.trim().is_empty())
                .unwrap_or_else(|| w("clk_times_up")),
            more: w(if repeat {
                "clk_keep_going"
            } else {
                "clk_add_minute"
            }),
            stop: w(if repeat {
                "clk_stop_repeating"
            } else {
                "clk_stop"
            }),
            ..base
        };
    }
    let (aid, _) = alarm_id(ring_id);
    let Some(a) = clock.alarm(aid) else {
        return base;
    };
    let done = clock.state.snoozes.get(aid).map_or(0, |x| x.done);
    let can = clock::snooze::can_snooze(s.int("snooze_limit"), done);
    let mins = clock::snooze::minutes(a.snooze, s.int("snooze"), s.bool("snooze_shorter"), done);
    let slide = s.text("stop_by") != "tap";
    RingView {
        label: if a.label.trim().is_empty() {
            w(if a.is_wake() {
                "clk_type_wake"
            } else {
                "clk_type_standard"
            })
        } else {
            a.label.trim().to_string()
        },
        more: if can {
            fill("clk_snooze_for", &[&mins.to_string()])
        } else {
            String::new()
        },
        no_more: if can {
            String::new()
        } else {
            w("clk_no_snoozes_left")
        },
        stop: w(if slide {
            "clk_slide_to_stop"
        } else {
            "clk_stop"
        }),
        slide,
        challenge: for_alarm(&a.challenge, &s.text("challenge")).to_string(),
        ..base
    }
}

/// A word to type for Prove you're awake (not the one before).
pub fn word(random: u64, before: Option<&str>) -> String {
    pick(random, before).to_string()
}

/// Whether what was typed is the word.
pub fn typed_right(word: &str, typed: &str) -> bool {
    matches(word, typed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::Fake;
    use clock::record::Alarm;
    use serde_json::json;

    #[test]
    fn the_screen_says_what_rings_and_how_to_stop_it() {
        let dir = tempfile::tempdir().unwrap();
        let phone = Fake::new();
        let mut c = Clock::open(&phone, Some(dir.path()));
        let mut a = Alarm::new(phone.now());
        a.label = "Work".into();
        c.put_alarm(&phone, "a", a);
        let v = view(&phone, &c, "a");
        assert_eq!(
            (v.kind.as_str(), v.time.as_str(), v.half.as_str()),
            ("Alarm", "8:00", "am")
        );
        assert_eq!(v.label, "Work");
        assert_eq!(v.more, "Snooze 10 min");
        assert!(v.slide);
        assert_eq!(v.stop, "Slide to stop");
        assert_eq!(v.challenge, "off");
        c.settings.set("snooze_limit", &json!(1)).unwrap();
        c.state
            .snoozes
            .insert("a".into(), crate::keep::Snooze { until: 0, done: 1 });
        c.settings.set("stop_by", &json!("tap")).unwrap();
        c.settings.set("challenge", &json!("shake")).unwrap();
        c.settings.set("shakes", &json!(200)).unwrap();
        let v = view(&phone, &c, "a#snooze");
        assert_eq!(v.more, "");
        assert_eq!(v.no_more, "No snoozes left");
        assert_eq!(v.stop, "Stop");
        assert_eq!(v.challenge, "shake");
        assert_eq!(v.shakes, 100, "at most 100 asked on the ringing screen");
        let t = crate::timers::start(&phone, &mut c, 60, "", true, "");
        let v = view(&phone, &c, &crate::timers::ring_id(&t));
        assert_eq!(v.kind, "Timer");
        assert_eq!(v.label, "Time's up");
        assert_eq!(v.more, "Keep going");
        assert_eq!(v.stop, "Stop repeating");
        let wd = word(3, None);
        assert!(typed_right(&wd, &format!(" {} ", wd.to_uppercase())));
        assert_ne!(word(3, Some(&wd)), wd);
    }
}
