//! Sleep (0.20.4's `Sleep` in `Wake.kt`): how long is enough, and when to go to bed. The Sleep Health Foundation
//! (Australia) recommends 7 to 9 hours a night for adults. Under 6 is red, 6 to 7 (or more than 10) yellow, 7 to
//! 10 green. Sleep cycles are about 90 minutes, with 15 minutes to fall asleep.

use crate::format::{hours_text, time_text};
use crate::words::{fill, w};

/// The least sleep a wake-up alarm can ask for (minutes).
pub const MIN_SLEEP: i64 = 60;
/// The most (16 hours).
pub const MAX_SLEEP: i64 = 16 * 60;
/// One sleep cycle.
pub const CYCLE: i64 = 90;
/// Time to fall asleep.
pub const FALL_ASLEEP: i64 = 15;
/// The "15 min less" and "15 min more" step.
pub const STEP: i64 = 15;

/// A sleep zone on the sleep wheel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zone {
    /// Under 6 hours.
    Red,
    /// 6 to 7 hours, or more than 10.
    Yellow,
    /// 7 to 10 hours.
    Green,
}

impl Zone {
    /// The zone for `minutes` of sleep.
    pub fn of(minutes: i64) -> Zone {
        if minutes < 6 * 60 {
            Zone::Red
        } else if minutes < 7 * 60 {
            Zone::Yellow
        } else if minutes <= 10 * 60 {
            Zone::Green
        } else {
            Zone::Yellow
        }
    }

    /// Its colour (0xRRGGBB): green #2E9E5B, yellow #E0A82E, red #D9534F.
    pub fn colour(self) -> u32 {
        match self {
            Zone::Green => 0x2E9E5B,
            Zone::Yellow => 0xE0A82E,
            Zone::Red => 0xD9534F,
        }
    }
}

/// The zone's words for `minutes` of sleep (yellow for too much has its own).
pub fn words(minutes: i64) -> String {
    w(match Zone::of(minutes) {
        Zone::Green => "clk_sleep_green",
        Zone::Yellow if minutes > 10 * 60 => "clk_sleep_long",
        Zone::Yellow => "clk_sleep_yellow",
        Zone::Red => "clk_sleep_red",
    })
}

/// Bedtime (hour, minute) to wake at `hour`:`minute` after `minutes` of sleep.
pub fn bedtime(hour: i8, minute: i8, minutes: i64) -> (i8, i8) {
    let t = (i64::from(hour) * 60 + i64::from(minute) - minutes).rem_euclid(1440);
    (
        i8::try_from(t / 60).unwrap_or(0),
        i8::try_from(t % 60).unwrap_or(0),
    )
}

/// "8 h 30 min of sleep · bed at 9:30 pm".
pub fn summary(hour: i8, minute: i8, minutes: i64, h24: bool) -> String {
    let (bh, bm) = bedtime(hour, minute, minutes);
    fill(
        "clk_sleep_summary",
        &[&hours_text(minutes), &time_text(bh, bm, h24)],
    )
}

/// "15 min less" or "15 min more" (`by` = -15 or 15): the new sleep goal, kept from 1 to 16 hours.
pub fn step(minutes: i64, by: i64) -> i64 {
    (minutes + by).clamp(MIN_SLEEP, MAX_SLEEP)
}

/// A bedtime between sleep cycles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cycle {
    /// How many cycles (6, 5 or 4).
    pub cycles: i64,
    /// The sleep it gives (minutes).
    pub sleep: i64,
    /// When to go to bed (hour, minute).
    pub bed: (i8, i8),
}

impl Cycle {
    /// The sleep goal choosing it sets: the sleep plus the time to fall asleep.
    pub fn sleep_goal(&self) -> i64 {
        self.sleep + FALL_ASLEEP
    }

    /// Its chip: "8:45 pm (9 h)".
    pub fn chip(&self, h24: bool) -> String {
        fill(
            "clk_sleep_cycle_chip",
            &[
                &time_text(self.bed.0, self.bed.1, h24),
                &hours_text(self.sleep),
            ],
        )
    }
}

/// Bedtimes that wake you between sleep cycles: six (9 h), five (7 h 30) and four (6 h), each 15 minutes earlier
/// to fall asleep.
pub fn cycles(hour: i8, minute: i8) -> [Cycle; 3] {
    [6, 5, 4].map(|n| {
        let sleep = n * CYCLE;
        Cycle {
            cycles: n,
            sleep,
            bed: bedtime(hour, minute, sleep + FALL_ASLEEP),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zones() {
        assert_eq!(Zone::of(5 * 60 + 59), Zone::Red);
        assert_eq!(Zone::of(6 * 60), Zone::Yellow);
        assert_eq!(Zone::of(6 * 60 + 30), Zone::Yellow);
        assert_eq!(Zone::of(7 * 60), Zone::Green);
        assert_eq!(Zone::of(9 * 60), Zone::Green);
        assert_eq!(Zone::of(10 * 60), Zone::Green);
        assert_eq!(Zone::of(10 * 60 + 1), Zone::Yellow);
        assert_eq!(Zone::of(11 * 60), Zone::Yellow);
        assert_eq!(Zone::Green.colour(), 0x2E9E5B);
        assert_eq!(Zone::Yellow.colour(), 0xE0A82E);
        assert_eq!(Zone::Red.colour(), 0xD9534F);
    }

    #[test]
    fn zone_words() {
        assert_eq!(
            words(480),
            "Right in the healthy range (7 to 9 hours is recommended for adults)."
        );
        assert_eq!(
            words(390),
            "A little under what's recommended (7 to 9 hours for adults)."
        );
        assert_eq!(
            words(660),
            "More than most adults need. That's fine now and then."
        );
        assert_eq!(
            words(300),
            "Well under what's recommended (7 to 9 hours for adults). Try for an earlier night."
        );
    }

    #[test]
    fn cycles_before_6_30_and_6_00() {
        let c = cycles(6, 30);
        assert_eq!(c.map(|c| c.sleep), [540, 450, 360]);
        assert_eq!(c.map(|c| c.bed), [(21, 15), (22, 45), (0, 15)]);
        let c = cycles(6, 0);
        assert_eq!(
            c.map(|c| c.chip(false)),
            ["8:45 pm (9 h)", "10:15 pm (7 h 30 min)", "11:45 pm (6 h)"]
        );
        assert_eq!(c.map(|c| c.sleep_goal()), [555, 465, 375]);
    }

    #[test]
    fn bedtime_and_steps() {
        assert_eq!(bedtime(6, 0, 510), (21, 30));
        assert_eq!(
            summary(6, 0, 510, false),
            "8 h 30 min of sleep · bed at 9:30 pm"
        );
        assert_eq!(step(480, -15), 465);
        assert_eq!(step(480, 15), 495);
        assert_eq!(step(60, -15), 60);
        assert_eq!(step(960, 15), 960);
    }
}
