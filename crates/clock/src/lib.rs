//! Plenty Clock's engine: the rules and data, with no screens and no phone calls. It keeps 0.20.4's facts exactly
//! (the record shapes, the setting keys and defaults, the sleep zones, the wake-up words, the vibration timings,
//! the snooze rules, the read-out's words), and works out when alarms ring with `jiff` and its bundled time zone
//! database.
//!
//! ```
//! use clock::record::Alarm;
//! use clock::schedule::{next_at, Rules};
//!
//! let tz = clock::world::zone("Australia/Brisbane").unwrap_or(jiff::tz::TimeZone::UTC);
//! let mut a = Alarm::new(0);
//! a.hour = 6;
//! a.minute = 30;
//! a.days = (1..=5).collect();
//! // Monday 7 December 2026, 8 am in Brisbane: next is Tuesday 6:30 am
//! let now = clock::schedule::moment(jiff::civil::date(2026, 12, 7), 8, 0, &tz).unwrap_or(0);
//! let at = next_at(&a, now, &tz, &Rules::default()).unwrap_or(0);
//! assert_eq!(at - now, (22 * 60 + 30) * 60_000);
//! ```

#![cfg_attr(test, recursion_limit = "512")]
#![cfg_attr(
    test,
    allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::indexing_slicing
    )
)]

pub mod challenge;
pub mod data;
pub mod format;
pub mod json;
pub mod readout;
pub mod record;
pub mod schedule;
pub mod settings;
pub mod share;
pub mod sleep;
pub mod snooze;
pub mod stopwatch;
pub mod sync;
pub mod timers;
pub mod vibes;
pub mod words;
pub mod world;
