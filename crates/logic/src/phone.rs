//! What Clock's logic asks of the phone. On Android the app's `android.rs` answers through Plenty Core's shell
//! (`plenty_shell::alarm`, `device`, `notify`, `ring`); in tests, [`crate::fake`] answers and remembers what was
//! asked. Everything has a harmless default, so a fake only writes what a test looks at.

use plenty_shell::alarm::{Due, Ring};
use plenty_shell::beeps::Beeps;

/// A notification Clock shows (missed alarms, timers, the stopwatch, reminders, "Are you awake?").
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Note {
    /// Clock's own number for it (the same number replaces it).
    pub id: i32,
    /// The channel, with 0.20.4's id (`missed`).
    pub channel: String,
    /// Its title.
    pub title: String,
    /// Its words.
    pub text: String,
    /// Up to three buttons: (id, words), coming back to the notification hook.
    pub actions: Vec<(String, String)>,
    /// It stays until Clock takes it away.
    pub ongoing: bool,
    /// A clock in it: (the moment, counting down to it when true, else up from it).
    pub clock: Option<(i64, bool)>,
    /// The place a tap opens Clock at (`timer`, `stopwatch`...).
    pub open: String,
    /// It goes by itself after this many ms (0: it stays).
    pub timeout_ms: i64,
    /// It fills the screen (over the lock screen).
    pub full_screen: bool,
    /// No sound or buzz.
    pub silent: bool,
}

/// Another app's shared list: each row as (column, words).
pub type Rows = Vec<Vec<(String, String)>>;

/// One event in the phone's calendars.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalEvent {
    /// Its id in the phone's calendar (for opening it).
    pub id: i64,
    /// Its title.
    pub title: String,
    /// When it starts (ms; an all-day one at midnight UTC, as Android keeps it).
    pub begin: i64,
    /// When it ends.
    pub end: i64,
    /// All day.
    pub all_day: bool,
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
    /// The device-protected files folder (0.20.4's small settings files are beside it, in `shared_prefs`).
    fn device_dir(&self) -> Option<std::path::PathBuf> {
        None
    }
    /// Time since the phone started, sleep included (Android's `elapsedRealtime`), in ms; 0 when not known.
    fn since_boot_ms(&self) -> i64 {
        0
    }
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
    /// Turns the alarm volume one step up or down, with Android's volume bar (Volume buttons: Change the volume).
    fn step_alarm_volume(&self, _up: bool) {}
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
    /// Sets every quiet wake-up at once (the shell's `alarm::plan_due`).
    fn plan_due(&self, _dues: &[Due]) -> Result<(), String> {
        Ok(())
    }
    /// Rings now (the shell's `ring::start`): "Are you awake?" with no answer.
    fn ring_now(&self, _ring: &Ring) {}
    /// The id of what's ringing now.
    fn ringing(&self) -> Option<String> {
        None
    }
    /// Starts beeps at planned times (the interval timer).
    fn beeps_start(&self, _beeps: &Beeps) {}
    /// Stops them.
    fn beeps_stop(&self) {}
    /// Reads lines aloud with this voice ("" for the best) and speed (0.5 to 2), with a Stop reading notification.
    fn speak(&self, _lines: &[String], _voice: &str, _speed: f32) {}
    /// Stops reading aloud.
    fn stop_speaking(&self) {}
    /// Whether calendar reading is allowed.
    fn calendar_allowed(&self) -> bool {
        false
    }
    /// The events between two moments in every shown calendar (declined ones left out); empty when not allowed.
    fn events(&self, _from: i64, _to: i64) -> Vec<CalEvent> {
        Vec::new()
    }
    /// The next event (two weeks ahead: the next timed one, else the next all-day one).
    fn next_event(&self) -> Option<CalEvent> {
        None
    }
    /// Another Plenty app's shared list (Plenty Weather's today, Plenty To Do's due to-dos).
    fn read_shared(&self, _address: &str) -> Option<Rows> {
        None
    }
    /// Fetches an https address (small; for Open-Meteo).
    fn fetch(&self, _url: &str) -> Result<Vec<u8>, String> {
        Err("no network here".into())
    }
    /// Runs Clock's background job `job` in `seconds`, on a network (replacing one of the same name not yet run).
    fn run_soon(&self, _job: &str, _seconds: i64) {}
    /// Runs Clock's background job `job` soon, on a network.
    fn run_job(&self, _job: &str) {}
    /// Something Clock keeps changed here: Sync with another device and through a folder try a short round soon.
    fn other_sync_soon(&self) {}
    /// Draws the home-screen widgets again and sets the tile's line.
    fn widgets_changed(&self, _tile: &str) {}
    /// Whether this build is a test build (reads the test builds of the other apps first).
    fn debug_build(&self) -> bool {
        false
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
