//! The alarm editor's draft (the handover's §5.2): the kind, the time, the sleep wheel, the days, the details, Waking
//! up and More, then Save (which plans the rings again) or leave (asked once when something changed).

use clock::format::{hours_text, time_text};
use clock::record::{Alarm, DEFAULT, STANDARD, WAKE};
use clock::sleep::{self, Zone};

use crate::keep::{new_id, Clock};
use crate::phone::Phone;
use crate::plan::replan;

/// The alarm being made or changed.
#[derive(Debug, Clone, PartialEq)]
pub struct Draft {
    /// Its id (None for a new alarm until it's saved).
    pub id: Option<String>,
    /// The alarm as it is now.
    pub alarm: Alarm,
    /// As it was when the editor opened.
    pub was: Alarm,
}

impl Draft {
    /// A new alarm (7:00, once, standard, as 0.20.4).
    pub fn new(now: i64) -> Draft {
        let a = Alarm::new(now);
        Draft {
            id: None,
            alarm: a.clone(),
            was: a,
        }
    }

    /// An alarm to change.
    pub fn of(id: &str, a: &Alarm) -> Draft {
        Draft {
            id: Some(id.to_string()),
            alarm: a.clone(),
            was: a.clone(),
        }
    }

    /// Something changed (leaving asks first).
    pub fn changed(&self) -> bool {
        self.alarm != self.was
    }

    /// Wake-up (true) or standard.
    pub fn set_wake(&mut self, wake: bool) {
        self.alarm.kind = if wake { WAKE } else { STANDARD }.to_string();
    }

    /// The time.
    pub fn set_time(&mut self, hour: u32, minute: u32) {
        self.alarm.hour = i8::try_from(hour.min(23)).unwrap_or(7);
        self.alarm.minute = i8::try_from(minute.min(59)).unwrap_or(0);
    }

    /// A day circle (plenty-ui's day: 1 Sunday .. 7 Saturday).
    pub fn toggle_day(&mut self, ui_day: i32, on: bool) {
        let d = i8::try_from((ui_day + 5).rem_euclid(7) + 1).unwrap_or(1);
        if on {
            self.alarm.days.insert(d);
            self.alarm.date.clear();
        } else {
            self.alarm.days.remove(&d);
        }
    }

    /// A Repeat chip: "weekdays", "weekends", "every" or "once".
    pub fn preset(&mut self, which: &str) {
        self.alarm.days = match which {
            "weekdays" => (1..=5).collect(),
            "weekends" => [6, 7].into_iter().collect(),
            "every" => (1..=7).collect(),
            _ => Default::default(),
        };
        if which != "once" {
            self.alarm.date.clear();
        }
    }

    /// Which Repeat chip is lit: "weekdays", "weekends", "every", "once" or "".
    pub fn preset_lit(&self) -> &'static str {
        let d: Vec<i8> = self.alarm.days.iter().copied().collect();
        match d.as_slice() {
            [] => "once",
            [1, 2, 3, 4, 5] => "weekdays",
            [6, 7] => "weekends",
            [1, 2, 3, 4, 5, 6, 7] => "every",
            _ => "",
        }
    }

    /// On a set date (None clears it).
    pub fn set_date(&mut self, day: Option<(i16, i8, i8)>) {
        match day.and_then(|(y, m, d)| jiff::civil::Date::new(y, m, d).ok()) {
            Some(d) => {
                self.alarm.date = format!("{:04}-{:02}-{:02}", d.year(), d.month(), d.day());
                self.alarm.days.clear();
            }
            None => self.alarm.date.clear(),
        }
    }

    /// The label (up to 100 characters).
    pub fn set_label(&mut self, text: &str) {
        self.alarm.label = text
            .chars()
            .filter(|c| !c.is_control())
            .take(clock::record::MAX_LABEL)
            .collect();
    }

    /// 15 min less (-15) or more (15) sleep.
    pub fn sleep_step(&mut self, by: i64) {
        self.alarm.sleep_minutes = sleep::step(self.alarm.sleep_minutes, by);
    }

    /// A sleep-cycle chip: bedtime between cycles (6, 5 or 4 of them).
    pub fn pick_cycle(&mut self, i: usize) {
        if let Some(c) = sleep::cycles(self.alarm.hour, self.alarm.minute).get(i) {
            self.alarm.sleep_minutes = c.sleep_goal();
        }
    }

    /// The sun handle dragged to `angle` degrees (0 at 12, clockwise): the alarm's time on the 12-hour face, to the
    /// nearest 5 minutes, in the half of the day nearer the time it had.
    pub fn drag_sun(&mut self, angle: f32) {
        let on_face = face_minutes(angle, 5);
        let now = i64::from(self.alarm.hour) * 60 + i64::from(self.alarm.minute);
        let pick = [on_face, on_face + 720]
            .into_iter()
            .min_by_key(|m| circular(*m, now, 1440))
            .unwrap_or(on_face);
        self.alarm.hour = i8::try_from(pick / 60 % 24).unwrap_or(7);
        self.alarm.minute = i8::try_from(pick % 60).unwrap_or(0);
    }

    /// The moon handle dragged to `angle`: bedtime on the face, to the nearest 15 minutes; the sleep goal follows
    /// (1 to 16 hours), nearer the one it had.
    pub fn drag_moon(&mut self, angle: f32) {
        let bed = face_minutes(angle, 15);
        let wake = i64::from(self.alarm.hour) * 60 + i64::from(self.alarm.minute);
        let base = (wake - bed).rem_euclid(720);
        let now = self.alarm.sleep_minutes;
        let pick = [base, base + 720]
            .into_iter()
            .filter(|s| (sleep::MIN_SLEEP..=sleep::MAX_SLEEP).contains(s))
            .min_by_key(|s| (s - now).abs())
            .unwrap_or(now);
        self.alarm.sleep_minutes = pick;
    }

    /// Saves it: a new alarm gets its id; it's on, and set from now. Plans every ring again. Gives the id and
    /// "Rings in 7 h 30 min".
    pub fn save(&mut self, phone: &dyn Phone, clock: &mut Clock) -> (String, Option<String>) {
        let id = match &self.id {
            Some(id) => id.clone(),
            None => new_id(clock.prefix.as_deref()),
        };
        self.alarm.on = true;
        self.alarm.set_at = phone.now();
        self.alarm.skip_until = 0;
        clock.state.snoozes.remove(&id);
        clock.put_alarm(phone, &id, self.alarm.clone());
        replan(phone, clock);
        self.id = Some(id.clone());
        self.was = self.alarm.clone();
        let said = crate::tab::rings_in(phone, clock, &self.alarm);
        (id, said)
    }
}

fn circular(a: i64, b: i64, around: i64) -> i64 {
    let d = (a - b).rem_euclid(around);
    d.min(around - d)
}

/// Minutes past 12 on a 12-hour face at `angle` degrees, to the nearest `step`.
pub fn face_minutes(angle: f32, step: i64) -> i64 {
    let a = if angle.is_finite() {
        angle.rem_euclid(360.0)
    } else {
        0.0
    };
    let m = (f64::from(a) / 360.0 * 720.0).round() as i64;
    ((m + step / 2) / step * step).rem_euclid(720)
}

/// Where minutes past midnight sit on the 12-hour face, in degrees (0 at 12, clockwise).
pub fn angle_of(minutes: i64) -> f32 {
    (minutes.rem_euclid(720) as f32) / 720.0 * 360.0
}

/// The sleep wheel, ready to draw: the handles' places, the arc and its colour, the words.
#[derive(Debug, Clone, PartialEq)]
pub struct Wheel {
    /// The moon handle (bedtime), degrees.
    pub moon: f32,
    /// The sun handle (the alarm), degrees.
    pub sun: f32,
    /// The arc from the moon to the sun, as SVG path commands in a 200 by 200 box (radius 80).
    pub arc: String,
    /// The arc's colour (0xRRGGBB).
    pub colour: u32,
    /// "8 h 30 min".
    pub sleep: String,
    /// "bed at 9:30 pm".
    pub bed: String,
    /// The zone's words.
    pub words: String,
    /// The three cycle chips.
    pub cycles: Vec<String>,
    /// The spoken description (0.20.4's clk_sleep_wheel, then the summary).
    pub spoken: String,
}

/// The point at `deg` on a circle of radius `r` around (100, 100).
pub fn point(deg: f32, r: f32) -> (f32, f32) {
    let rad = deg.to_radians();
    (100.0 + r * rad.sin(), 100.0 - r * rad.cos())
}

/// The sleep wheel for an alarm.
pub fn wheel(a: &Alarm, h24: bool) -> Wheel {
    let wake = i64::from(a.hour) * 60 + i64::from(a.minute);
    let (bh, bm) = sleep::bedtime(a.hour, a.minute, a.sleep_minutes);
    let bed = i64::from(bh) * 60 + i64::from(bm);
    let moon = angle_of(bed);
    let sun = angle_of(wake);
    let sweep = (a.sleep_minutes.rem_euclid(720)) as f32 / 720.0 * 360.0;
    let r = 80.0;
    let (x1, y1) = point(moon, r);
    let arc = if a.sleep_minutes >= 720 {
        // half a day or more: the whole ring
        format!("M 100 20 A 80 80 0 1 1 99.99 20 M {x1:.2} {y1:.2}",)
    } else {
        let (x2, y2) = point(sun, r);
        let large = if sweep > 180.0 { 1 } else { 0 };
        format!("M {x1:.2} {y1:.2} A 80 80 0 {large} 1 {x2:.2} {y2:.2}")
    };
    let summary = sleep::summary(a.hour, a.minute, a.sleep_minutes, h24);
    Wheel {
        moon,
        sun,
        arc,
        colour: Zone::of(a.sleep_minutes).colour(),
        sleep: hours_text(a.sleep_minutes),
        bed: crate::fill("clk_bed_at", &[&time_text(bh, bm, h24)]),
        words: sleep::words(a.sleep_minutes),
        cycles: sleep::cycles(a.hour, a.minute)
            .iter()
            .map(|c| c.chip(h24))
            .collect(),
        spoken: format!("{} {summary}", crate::w("clk_sleep_wheel")),
    }
}

/// "As in Settings (Off)" or the alarm's own choice, for Prove you're awake, Are you awake? and the read-out.
pub fn own_or_settings(own: &str, settings_value: &str, name: impl Fn(&str) -> String) -> String {
    if own == DEFAULT || own.is_empty() {
        crate::fill("clk_as_in_settings", &[&name(settings_value)])
    } else {
        name(own)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::{Fake, MONDAY_8AM};

    #[test]
    fn the_draft_changes_and_saves_with_a_plan() {
        let dir = tempfile::tempdir().unwrap();
        let phone = Fake::new();
        let mut c = Clock::open(&phone, Some(dir.path()));
        let mut d = Draft::new(MONDAY_8AM);
        assert!(!d.changed());
        d.set_time(6, 0);
        d.preset("weekdays");
        assert_eq!(d.preset_lit(), "weekdays");
        assert!(d.changed());
        let n = phone.plan_count();
        let (id, said) = d.save(&phone, &mut c);
        assert_eq!(phone.plan_count(), n + 1, "saving plans the rings");
        assert_eq!(said.as_deref(), Some("Rings in 22 h 0 min"));
        assert!(!d.changed());
        assert_eq!(phone.last_plan()[0].id, id);
        assert!(c.alarm(&id).is_some());
    }

    #[test]
    fn days_from_the_circles() {
        let mut d = Draft::new(0);
        d.toggle_day(1, true); // Sunday
        d.toggle_day(2, true); // Monday
        assert_eq!(d.alarm.days.iter().copied().collect::<Vec<_>>(), vec![1, 7]);
        d.toggle_day(1, false);
        assert_eq!(d.alarm.days.iter().copied().collect::<Vec<_>>(), vec![1]);
        d.set_date(Some((2026, 12, 19)));
        assert_eq!(d.alarm.date, "2026-12-19");
        assert!(d.alarm.days.is_empty());
        d.preset("every");
        assert!(d.alarm.date.is_empty());
    }

    #[test]
    fn the_sleep_wheel() {
        let mut a = Alarm::new(0);
        a.hour = 6;
        a.minute = 0;
        a.sleep_minutes = 510;
        let w = wheel(&a, false);
        assert_eq!(w.sleep, "8 h 30 min");
        assert_eq!(w.bed, "bed at 9:30 pm");
        assert_eq!(w.colour, 0x2E9E5B);
        assert_eq!(w.sun, 180.0);
        assert_eq!(w.moon, 285.0);
        assert_eq!(
            w.cycles,
            vec!["8:45 pm (9 h)", "10:15 pm (7 h 30 min)", "11:45 pm (6 h)"]
        );
        assert!(w.arc.starts_with("M "));
        let mut d = Draft::of("a", &a);
        d.sleep_step(-15);
        assert_eq!(d.alarm.sleep_minutes, 495);
        d.pick_cycle(1);
        assert_eq!(d.alarm.sleep_minutes, 465);
        // the sun at 3 o'clock: 3:00 am (nearer 6:00 am than 3 pm)
        d.drag_sun(90.0);
        assert_eq!((d.alarm.hour, d.alarm.minute), (3, 0));
        d.set_time(6, 0);
        // the moon at 10 o'clock: bed at 10 pm, 8 hours
        d.drag_moon(300.0);
        assert_eq!(d.alarm.sleep_minutes, 480);
        assert_eq!(face_minutes(359.9, 5), 0);
        a.sleep_minutes = 300;
        assert_eq!(wheel(&a, true).colour, 0xD9534F);
    }
}
