//! Snoozing (0.20.4's `Ringing.snoozeMinutes`, `shorter` and `canSnooze`): the alarm's own length or Settings',
//! a limit (0: none), and a quarter shorter each time if Settings say so, never under a third of it or a minute.

use crate::words::{fill, w};

/// The snooze length for an alarm whose own is `alarm_snooze` (0: Settings'), `settings_snooze` in Settings,
/// after `done` snoozes this ring.
pub fn minutes(alarm_snooze: i64, settings_snooze: i64, shorter_each_time: bool, done: i64) -> i64 {
    let base = if alarm_snooze > 0 {
        alarm_snooze
    } else {
        settings_snooze.max(1)
    };
    if shorter_each_time {
        shorter(base, done)
    } else {
        base
    }
}

/// `base` minutes after `done` snoozes: a quarter less each time, down to a third of it (at least 1). Worked as
/// 0.20.4 did, in single-precision, rounding halves up.
pub fn shorter(base: i64, done: i64) -> i64 {
    let done = done.clamp(0, 1000) as f32;
    let base = base.clamp(0, 100_000) as f32;
    let factor = (1.0f32 - 0.25f32 * done).max(1.0f32 / 3.0);
    // Java's Math.round(float): floor(x + 0.5)
    let rounded = (base * factor + 0.5).floor() as i64;
    rounded.max(1)
}

/// Snoozes are left for this ring: `limit` 0 is no limit.
pub fn can_snooze(limit: i64, done: i64) -> bool {
    limit <= 0 || done < limit
}

/// When a snooze of `minutes` from `now_ms` rings.
pub fn until(now_ms: i64, minutes: i64) -> i64 {
    now_ms.saturating_add(minutes.max(1).saturating_mul(60_000))
}

/// The ringing screen's button: "Snooze 10 min", or "No snoozes left".
pub fn button_words(minutes: i64, can: bool) -> String {
    if can {
        fill("clk_snooze_for", &[&minutes.to_string()])
    } else {
        w("clk_no_snoozes_left")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shorter_each_time_as_0_20_4() {
        assert_eq!(shorter(10, 0), 10);
        assert_eq!(shorter(10, 1), 8);
        assert_eq!(shorter(10, 2), 5);
        assert_eq!(shorter(10, 5), 3);
        assert_eq!(shorter(1, 4), 1);
        assert_eq!(shorter(9, 1), 7);
        assert_eq!(shorter(60, 3), 20);
        assert_eq!(shorter(2, 9), 1);
    }

    #[test]
    fn never_under_a_minute() {
        for base in 1..=60 {
            for done in 0..20 {
                assert!(shorter(base, done) >= 1);
                assert!(shorter(base, done) <= base);
            }
        }
        assert_eq!(minutes(0, 0, false, 0), 1);
    }

    #[test]
    fn lengths_and_limits() {
        assert_eq!(minutes(0, 10, false, 3), 10);
        assert_eq!(minutes(5, 10, false, 3), 5);
        assert_eq!(minutes(0, 10, true, 1), 8);
        assert!(can_snooze(0, 99));
        assert!(can_snooze(3, 2));
        assert!(!can_snooze(3, 3));
        assert_eq!(until(0, 10), 600_000);
        assert_eq!(button_words(10, true), "Snooze 10 min");
        assert_eq!(button_words(10, false), "No snoozes left");
    }
}
