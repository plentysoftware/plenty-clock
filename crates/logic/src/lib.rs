//! Plenty Clock's app logic, with no screens: what the Slint app (`crates/app`) and the shell's alarm hook both use.
//!
//! - [`phone::Phone`]: everything the logic asks of the phone (the shell on Android, a fake in tests).
//! - [`keep`]: alarms and groups in Plenty Core's store (the engine's record shapes), Clock's settings and its own
//!   small state in device-protected storage, and the locked copy (`alarms-locked.json`).
//! - [`plan`]: every ring worked out from the alarms, handed to the shell at once, after every change.
//! - [`events`]: the shell's alarm events (fired, snooze, stop, missed, restarts).
//! - [`warning`]: the warning card's checks, worst first.
//! - [`tab`]: the Alarms tab (cards, groups, pinned items) and what holding cards does.
//! - [`editor`]: the alarm editor's draft and the sleep wheel.
//! - [`pages`]: Clock's own Settings pages.

#![cfg_attr(
    test,
    allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::indexing_slicing
    )
)]

pub mod editor;
pub mod events;
pub mod extras;
pub mod ha;
pub mod keep;
pub mod othersync;
pub mod pages;
pub mod phone;
pub mod plan;
pub mod readout;
pub mod ringing;
pub mod sync;
pub mod tab;
pub mod takeover;
pub mod timers;
pub mod warning;
pub mod world;
pub mod yours;

#[cfg(test)]
pub mod fake;

/// A word: Clock's own (the engine's words), else Plenty Core's.
pub fn w(key: &str) -> String {
    if clock::words::has(key) {
        clock::words::w(key)
    } else {
        plenty_ui::words::word(key).to_string()
    }
}

/// A word with its blanks filled (`%s`, `%1$s`, `%d`).
pub fn fill(key: &str, args: &[&str]) -> String {
    clock::words::fill_text(&w(key), args)
}

/// A counted word (`key#one` or `key#other`).
pub fn count(key: &str, n: i64) -> String {
    clock::words::count(key, n)
}

/// The app's own colours (0.20.4's `plenty_default_bar` and `plenty_default_accent`).
pub const BAR: u32 = 0x3B4A57;
/// The app's accent.
pub const ACCENT: u32 = 0xFFC23D;
