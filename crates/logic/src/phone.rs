//! What Clock's logic asks of the phone. On Android the app's `android.rs` answers through Plenty Core's shell
//! (`plenty_shell::alarm`, `device`, `notify`, `ring`); in tests, [`crate::fake`] answers and remembers what was
//! asked. Everything has a harmless default, so a fake only writes what a test looks at.

use plenty_shell::alarm::Ring;

/// A notification Clock shows (missed alarms).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    /// Clock's own number for it (the same number replaces it).
    pub id: i32,
    /// The channel, with 0.20.4's id (`missed`).
    pub channel: String,
    /// Its title.
    pub title: String,
    /// Its words.
    pub text: String,
}

/// A notification channel Clock makes, with 0.20.4's ids.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Channel {
    /// Its id (`ringing`, `missed`...).
    pub id: &'static str,
    /// Its name in Android's settings.
    pub name: String,
    /// 0 low (quiet), 1 default, 2 high; the ringing one is made by the shell's own `Channel::ringing`.
    pub level: u8,
    /// The ringing channel (silent, through Do Not Disturb, public).
    pub ringing: bool,
}

/// The phone, as Clock's logic sees it.
pub trait Phone {
    /// Now, in ms since 1970.
    fn now(&self) -> i64;
    /// The phone's time zone (an IANA name, "Australia/Brisbane").
    fn zone(&self) -> String;
    /// Sets every ring at once, taking away any other (the shell's `alarm::plan`).
    fn plan(&self, rings: &[Ring]) -> Result<(), String>;
    /// A file in device-protected storage (readable before the first unlock).
    fn device_read(&self, name: &str) -> Option<Vec<u8>>;
    /// Writes a file in device-protected storage, whole.
    fn device_write(&self, name: &str, bytes: &[u8]) -> Result<(), String>;
    /// The phone has been unlocked since it started (the usual storage can be read).
    fn unlocked(&self) -> bool {
        true
    }
    /// Makes a notification channel (made again each start: Android keeps the person's choices).
    fn make_channel(&self, _channel: &Channel) {}
    /// Shows a notification.
    fn notify(&self, _note: &Note) {}
    /// Takes a notification away.
    fn cancel_note(&self, _id: i32) {}
    /// Stops whatever is ringing.
    fn stop_ringing(&self) {}
    /// Whether Clock may show notifications at all.
    fn notifications_allowed(&self) -> bool {
        true
    }
    /// Whether a notification channel (or its group) is blocked in Android's settings.
    fn channel_blocked(&self, _channel: &str) -> bool {
        false
    }
    /// Whether Android lets Clock ring on the minute ("Alarms and reminders").
    fn exact_allowed(&self) -> bool {
        true
    }
    /// Whether Android lets a ringing alarm fill the screen over the lock screen.
    fn full_screen_allowed(&self) -> bool {
        true
    }
    /// The alarm volume and its most.
    fn alarm_volume(&self) -> (i32, i32) {
        (5, 7)
    }
    /// Whether battery saving may hold Clock back.
    fn battery_restricted(&self) -> bool {
        false
    }
    /// Asks Android for a runtime permission (`notifications`, `calendar`).
    fn ask(&self, _permission: &str) {}
    /// Opens one of Android's settings pages (`notifications`, `channel:ringing`, `exact_alarms`, `full_screen`,
    /// `battery`, `app`).
    fn open_page(&self, _page: &str) {}
    /// The all-day days in a holidays calendar from today for a year (y, m, d), empty when it can't be read.
    fn holidays(&self, _calendar: i64) -> Vec<(i16, i8, i8)> {
        Vec::new()
    }
    /// A line in the phone's log: ids and counts only.
    fn log(&self, _line: &str) {}
}

/// The channels Clock makes, with 0.20.4's ids, so the person's Android choices carry across.
pub fn channels() -> Vec<Channel> {
    let c = |id: &'static str, key: &str, level: u8| Channel {
        id,
        name: crate::w(key),
        level,
        ringing: false,
    };
    vec![
        Channel {
            id: "ringing",
            name: crate::w("clk_channel_ringing"),
            level: 2,
            ringing: true,
        },
        c("timers", "clk_channel_timers", 0),
        c("upcoming", "clk_channel_upcoming", 0),
        c("bedtime", "clk_channel_bedtime", 1),
        c("missed", "clk_channel_missed", 1),
        c("intervals", "clk_channel_intervals", 0),
        c("readout", "clk_channel_readout", 0),
    ]
}

/// Makes every channel.
pub fn make_channels(phone: &dyn Phone) {
    for ch in channels() {
        phone.make_channel(&ch);
    }
}

/// The missed-alarm notification's number.
pub const MISSED_NOTE: i32 = 4100;
