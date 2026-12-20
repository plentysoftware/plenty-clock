//! Clock's settings: every key in the handover's §8 with 0.20.4's default and range (`ClockPrefs` in
//! `ClockStore.kt`), which ones stay on this phone (`phoneOnly`), and the "Stays on this phone" note made from them.
//!
//! Two ways in:
//! - [`check`]: strict, for a settings page. A value out of range, of the wrong kind, or not allowed is refused.
//! - [`accept`]: 0.20.4's way for settings from elsewhere (another phone, a file, a backup): a known key with the
//!   right kind of value; a whole number out of range is brought into it; anything else is skipped.

use serde_json::{Map, Value};

use crate::record::{is_music, ok_date, ok_entity, safe_sound, MAX_LABEL};
use crate::words::{fill, w};

/// What kind of value a setting takes, its default and what it allows.
#[derive(Debug, Clone, Copy)]
pub enum SettingKind {
    /// A switch.
    Bool(bool),
    /// A whole number from `min` to `max`.
    Int {
        /// The default.
        default: i64,
        /// The least allowed.
        min: i64,
        /// The most allowed.
        max: i64,
    },
    /// Text that `check` allows.
    Text {
        /// The default.
        default: &'static str,
        /// What's allowed.
        check: fn(&str) -> bool,
    },
    /// A long whole number (a calendar's id; -1 none).
    Long(i64),
}

/// One setting.
#[derive(Debug, Clone, Copy)]
pub struct Setting {
    /// Its key, exactly as 0.20.4's.
    pub key: &'static str,
    /// Its kind, default and range.
    pub kind: SettingKind,
}

impl Setting {
    /// Its default as JSON.
    pub fn default_value(&self) -> Value {
        match self.kind {
            SettingKind::Bool(b) => Value::from(b),
            SettingKind::Int { default, .. } => Value::from(default),
            SettingKind::Text { default, .. } => Value::from(default),
            SettingKind::Long(l) => Value::from(l),
        }
    }
}

const fn b(key: &'static str, default: bool) -> Setting {
    Setting {
        key,
        kind: SettingKind::Bool(default),
    }
}

const fn i(key: &'static str, default: i64, min: i64, max: i64) -> Setting {
    Setting {
        key,
        kind: SettingKind::Int { default, min, max },
    }
}

const fn t(key: &'static str, default: &'static str, check: fn(&str) -> bool) -> Setting {
    Setting {
        key,
        kind: SettingKind::Text { default, check },
    }
}

fn plain(v: &str, max: usize) -> bool {
    v.chars().count() <= max && !v.chars().any(|c| (c as u32) < 0x20)
}

fn number_in(v: &str, lo: f64, hi: f64) -> bool {
    v.is_empty()
        || v.trim()
            .parse::<f64>()
            .is_ok_and(|n| n.is_finite() && (lo..=hi).contains(&n))
}

/// Wake-up lights: up to 20 entities, separated by commas.
pub fn ok_lights(v: &str) -> bool {
    let list: Vec<&str> = v.split(',').filter(|s| !s.trim().is_empty()).collect();
    list.len() <= 20 && list.iter().all(|e| ok_entity(e.trim()))
}

/// Every setting, in 0.20.4's `DEFAULTS` order.
pub const SETTINGS: &[Setting] = &[
    // ringing
    i("snooze", 10, 1, 60),
    i("silence_after", 10, 0, 60),
    b("louder", true),
    t("volume_buttons", "snooze", |v| {
        ["snooze", "stop", "volume"].contains(&v)
    }),
    t("stop_by", "swipe", |v| ["swipe", "tap"].contains(&v)),
    b("big_ringing", false),
    t("flip", "off", |v| ["off", "snooze", "stop"].contains(&v)),
    t("shake", "off", |v| ["off", "snooze"].contains(&v)),
    t("vibration", "pulse", |v| {
        crate::vibes::Vibe::parse(v).is_some()
    }),
    i("snooze_limit", 0, 0, 10),
    b("snooze_shorter", false),
    // sounds (this phone's)
    t("alarm_sound", "", |v| safe_sound(v) == v),
    t("alarm_sound_name", "", |v| plain(v, MAX_LABEL)),
    t("timer_sound", "", |v| safe_sound(v) == v && !is_music(v)),
    t("timer_sound_name", "", |v| plain(v, MAX_LABEL)),
    // waking up
    t("challenge", "off", |v| {
        ["off", "type", "shake"].contains(&v)
    }),
    i("shakes", 30, 5, 200),
    b("awake_check", false),
    i("awake_minutes", 3, 1, 30),
    b("readout", false),
    b("readout_date", true),
    b("readout_weather", true),
    b("readout_events", true),
    b("readout_todos", true),
    b("readout_quote", false),
    b("readout_alarms", true),
    t("readout_voice", "", |v| plain(v, 200)),
    i("readout_speed", 95, 50, 200),
    t("readout_name", "", |v| plain(v, 40)),
    t("weather_place", "", |v| plain(v, 200)),
    t("weather_lat", "", |v| number_in(v, -90.0, 90.0)),
    t("weather_lon", "", |v| number_in(v, -180.0, 180.0)),
    i("bedtime_lead", 30, 0, 120),
    // alarms list and before it rings
    b("next_event", false),
    i("upcoming", 120, 0, 1440),
    Setting {
        key: "holidays_calendar",
        kind: SettingKind::Long(-1),
    },
    t("holidays_name", "", |v| plain(v, 200)),
    t("paused_until", "", |v| v.is_empty() || ok_date(v)),
    // looks, timers, stopwatch, bedside
    b("seconds", false),
    b("home_city", true),
    t("tab", "alarms", |v| {
        ["alarms", "world", "timer", "stopwatch"].contains(&v)
    }),
    b("keep_screen_on", false),
    i("interval_work", 40, 5, 3600),
    i("interval_rest", 20, 0, 3600),
    i("interval_rounds", 8, 1, 99),
    b("night_red", true),
    i("night_bright", 30, 1, 100),
    b("night_seconds", false),
    // Home Assistant (the token is kept apart, sealed, and never leaves the phone)
    t("ha", "off", |v| ["off", "server", "direct"].contains(&v)),
    t("ha_address", "", |v| plain(v, 2000)),
    t("ha_lights", "", ok_lights),
    i("ha_lead", 15, 1, 120),
    b("ha_events", true),
];

/// Settings that stay on this phone: never sent to your other phones, a settings file or a backup, and never
/// taken from one (0.20.4's `THIS_PHONE`).
pub const PHONE_ONLY: [&str; 8] = [
    "tab",
    "ha_address",
    "alarm_sound",
    "alarm_sound_name",
    "timer_sound",
    "timer_sound_name",
    "holidays_calendar",
    "holidays_name",
];

/// The "Stays on this phone" note's parts, each with the phone-only settings it stands for, in the note's order.
pub const STAYS_PARTS: [(&str, &[&str]); 3] = [
    (
        "clk_stays_sounds",
        &[
            "alarm_sound",
            "alarm_sound_name",
            "timer_sound",
            "timer_sound_name",
        ],
    ),
    (
        "clk_stays_holidays",
        &["holidays_calendar", "holidays_name"],
    ),
    ("clk_stays_ha", &["ha_address"]),
];

/// Phone-only settings the note doesn't name: which tab was open last isn't something anyone thinks of as data.
pub const STAYS_UNSAID: [&str; 1] = ["tab"];

/// The parts of the note, in order: those for the phone-only settings, then "anything ringing right now"
/// (running timers, snoozes: this phone's state, never a setting).
pub fn stays_on_phone_parts() -> Vec<String> {
    let mut parts: Vec<String> = STAYS_PARTS.iter().map(|(k, _)| w(k)).collect();
    parts.push(w("clk_stays_ringing"));
    parts
}

/// "Stays on this phone, never sent: alarm and timer sounds, the holidays calendar, the Home Assistant address and
/// token, and anything ringing right now."
pub fn stays_on_phone_note() -> String {
    let parts = stays_on_phone_parts();
    let list = match parts.split_last() {
        Some((last, rest)) if !rest.is_empty() => {
            format!("{}, {} {last}", rest.join(", "), w("clk_ro_and"))
        }
        Some((last, _)) => last.clone(),
        None => String::new(),
    };
    fill("clk_stays_title", &[&list])
}

/// A setting by its key.
pub fn find(key: &str) -> Option<&'static Setting> {
    SETTINGS.iter().find(|s| s.key == key)
}

/// A setting that stays on this phone.
pub fn is_phone_only(key: &str) -> bool {
    PHONE_ONLY.contains(&key)
}

/// A secret by its name, as Plenty's shared rules see one (passwords, tokens, addresses, keys...): never written
/// to a file or sent, and never read from one.
pub fn is_secret(name: &str) -> bool {
    const ANYWHERE: [&str; 19] = [
        "password",
        "passcode",
        "passphrase",
        "pincode",
        "pattern",
        "token",
        "secret",
        "cookie",
        "session",
        "protection",
        "protected_folder",
        "server",
        "address",
        "lock_timestamp",
        "retry",
        "countdown",
        "keystore",
        "passkey",
        "apikey",
    ];
    const WORDS: [&str; 8] = [
        "pin", "pins", "key", "keys", "hash", "hashes", "url", "urls",
    ];
    let lower = name.to_lowercase();
    if ANYWHERE.iter().any(|s| lower.contains(s)) {
        return true;
    }
    // words: split at anything not a letter or digit, and where a capital follows a small letter or digit
    let mut words: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut prev_small = false;
    for c in name.chars() {
        if !c.is_ascii_alphanumeric() {
            words.push(std::mem::take(&mut cur));
            prev_small = false;
            continue;
        }
        if c.is_ascii_uppercase() && prev_small {
            words.push(std::mem::take(&mut cur));
        }
        prev_small = c.is_ascii_lowercase() || c.is_ascii_digit();
        cur.push(c);
    }
    words.push(cur);
    words
        .iter()
        .any(|w| WORDS.contains(&w.to_lowercase().as_str()))
        || WORDS.iter().any(|w| lower.ends_with(w))
}

/// Why a setting was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingError {
    /// Clock has no setting by that name.
    Unknown,
    /// The wrong kind of value (text for a switch).
    WrongKind,
    /// A number outside the setting's range.
    OutOfRange,
    /// Text the setting doesn't allow.
    NotAllowed,
}

fn as_whole(v: &Value) -> Option<i64> {
    let n = v.as_number()?;
    n.as_i64().or_else(|| {
        n.as_f64()
            .filter(|f| f.is_finite() && f.fract() == 0.0)
            .map(|f| f as i64)
    })
}

/// A value for a settings page: allowed exactly as it is, or refused with why.
pub fn check(key: &str, value: &Value) -> Result<Value, SettingError> {
    let s = find(key).ok_or(SettingError::Unknown)?;
    match s.kind {
        SettingKind::Bool(_) => value
            .as_bool()
            .map(Value::from)
            .ok_or(SettingError::WrongKind),
        SettingKind::Int { min, max, .. } => {
            let n = as_whole(value).ok_or(SettingError::WrongKind)?;
            if (min..=max).contains(&n) {
                Ok(Value::from(n))
            } else {
                Err(SettingError::OutOfRange)
            }
        }
        SettingKind::Text { check, .. } => {
            let v = value.as_str().ok_or(SettingError::WrongKind)?;
            if check(v) {
                Ok(Value::from(v))
            } else {
                Err(SettingError::NotAllowed)
            }
        }
        SettingKind::Long(_) => as_whole(value)
            .map(Value::from)
            .ok_or(SettingError::WrongKind),
    }
}

/// A setting from elsewhere as Clock can use it (0.20.4's `ClockPrefs.accept`): the right kind of value, a whole
/// number brought into range (a fraction cut short), text only if allowed; `None` for anything else.
pub fn accept(key: &str, value: &Value) -> Option<Value> {
    let s = find(key)?;
    match s.kind {
        SettingKind::Bool(_) => value.as_bool().map(Value::from),
        SettingKind::Int { min, max, .. } => {
            let n = value.as_number()?;
            let n = n
                .as_i64()
                .or_else(|| n.as_f64().map(|f| if f.is_nan() { 0 } else { f as i64 }))?;
            Some(Value::from(n.clamp(min, max)))
        }
        SettingKind::Text { check, .. } => value.as_str().filter(|v| check(v)).map(Value::from),
        SettingKind::Long(_) => value.as_i64().map(Value::from),
    }
}

/// The settings on this phone: only the ones changed from their defaults are kept, as 0.20.4's settings file did.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Settings {
    values: Map<String, Value>,
}

impl Settings {
    /// No setting changed.
    pub fn new() -> Self {
        Settings::default()
    }

    /// From a settings file's values (the takeover from 0.20.4's `plenty_clock`): every known value is accepted
    /// as [`accept`] would; the vibration pattern kept as `pattern` before 0.20.1 becomes `vibration`.
    pub fn from_map(values: &Map<String, Value>) -> Self {
        let mut s = Settings::new();
        for (k, v) in values {
            if let Some(ok) = accept(k, v) {
                s.values.insert(k.clone(), ok);
            }
        }
        if !s.values.contains_key("vibration") {
            if let Some(p) = values
                .get("pattern")
                .and_then(Value::as_str)
                .and_then(crate::vibes::Vibe::parse)
            {
                s.values.insert("vibration".into(), Value::from(p.key()));
            }
        }
        s
    }

    /// The values set (not defaults).
    pub fn values(&self) -> &Map<String, Value> {
        &self.values
    }

    /// A setting's value, or its default.
    pub fn get(&self, key: &str) -> Option<Value> {
        self.values
            .get(key)
            .cloned()
            .or_else(|| find(key).map(Setting::default_value))
    }

    /// A switch's value (false for a key that isn't a switch).
    pub fn bool(&self, key: &str) -> bool {
        match find(key).map(|s| s.kind) {
            Some(SettingKind::Bool(d)) => {
                self.values.get(key).and_then(Value::as_bool).unwrap_or(d)
            }
            _ => false,
        }
    }

    /// A whole number's value, always in its range (0 for a key that isn't a number).
    pub fn int(&self, key: &str) -> i64 {
        match find(key).map(|s| s.kind) {
            Some(SettingKind::Int { default, min, max }) => self
                .values
                .get(key)
                .and_then(Value::as_i64)
                .unwrap_or(default)
                .clamp(min, max),
            Some(SettingKind::Long(d)) => self.values.get(key).and_then(Value::as_i64).unwrap_or(d),
            _ => 0,
        }
    }

    /// A text setting's value ("" for a key that isn't text).
    pub fn text(&self, key: &str) -> String {
        match find(key).map(|s| s.kind) {
            Some(SettingKind::Text { default, check }) => self
                .values
                .get(key)
                .and_then(Value::as_str)
                .filter(|v| check(v))
                .unwrap_or(default)
                .to_string(),
            _ => String::new(),
        }
    }

    /// The vibration pattern alarms use unless they have their own.
    pub fn vibration(&self) -> crate::vibes::Vibe {
        crate::vibes::Vibe::or_pulse(&self.text("vibration"))
    }

    /// Changes a setting from a settings page ([`check`]): refused values change nothing.
    pub fn set(&mut self, key: &str, value: &Value) -> Result<(), SettingError> {
        let v = check(key, value)?;
        self.values.insert(key.to_string(), v);
        Ok(())
    }

    /// Back to its default.
    pub fn reset(&mut self, key: &str) {
        self.values.remove(key);
    }

    /// Reset all settings (Your data): this phone's own stay.
    pub fn reset_all(&mut self) {
        self.values.retain(|k, _| is_phone_only(k));
    }

    /// Settings from another phone, a settings file or a backup (0.20.4's `ClockSettingsSync.apply`): only settings
    /// Clock has, each [`accept`]ed; never this phone's own or anything secret. Returns how many were taken.
    pub fn apply(&mut self, values: &Map<String, Value>) -> usize {
        let mut n = 0;
        for (k, v) in values {
            if is_phone_only(k) || is_secret(k) {
                continue;
            }
            if let Some(ok) = accept(k, v) {
                self.values.insert(k.clone(), ok);
                n += 1;
            }
        }
        n
    }

    /// The settings that go to your other phones, a backup or an export (0.20.4's `snapshot`): those set here,
    /// sorted by key, without this phone's own or anything secret.
    pub fn snapshot(&self) -> Map<String, Value> {
        let mut keys: Vec<&String> = self
            .values
            .keys()
            .filter(|k| !is_phone_only(k) && !is_secret(k))
            .collect();
        keys.sort();
        keys.into_iter()
            .filter_map(|k| self.values.get(k).map(|v| (k.clone(), v.clone())))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn every_key_and_default_from_0_20_4() {
        let expected = json!({
            "snooze": 10, "silence_after": 10, "louder": true, "volume_buttons": "snooze", "stop_by": "swipe",
            "big_ringing": false, "flip": "off", "shake": "off", "vibration": "pulse", "snooze_limit": 0,
            "snooze_shorter": false, "alarm_sound": "", "alarm_sound_name": "", "timer_sound": "", "timer_sound_name": "",
            "challenge": "off", "shakes": 30, "awake_check": false, "awake_minutes": 3, "readout": false,
            "readout_date": true, "readout_weather": true, "readout_events": true, "readout_todos": true,
            "readout_quote": false, "readout_alarms": true, "readout_voice": "", "readout_speed": 95, "readout_name": "",
            "weather_place": "", "weather_lat": "", "weather_lon": "", "bedtime_lead": 30,
            "next_event": false, "upcoming": 120, "holidays_calendar": -1, "holidays_name": "", "paused_until": "",
            "seconds": false, "home_city": true, "tab": "alarms", "keep_screen_on": false, "interval_work": 40,
            "interval_rest": 20, "interval_rounds": 8, "night_red": true, "night_bright": 30, "night_seconds": false,
            "ha": "off", "ha_address": "", "ha_lights": "", "ha_lead": 15, "ha_events": true
        });
        let mine: Map<String, Value> = SETTINGS
            .iter()
            .map(|s| (s.key.to_string(), s.default_value()))
            .collect();
        assert_eq!(Value::Object(mine), expected);
        // every default passes its own check
        for s in SETTINGS {
            assert_eq!(
                check(s.key, &s.default_value()),
                Ok(s.default_value()),
                "{}",
                s.key
            );
        }
    }

    #[test]
    fn every_range_accepts_and_refuses() {
        let ranges = [
            ("snooze", 1, 60),
            ("silence_after", 0, 60),
            ("snooze_limit", 0, 10),
            ("shakes", 5, 200),
            ("awake_minutes", 1, 30),
            ("readout_speed", 50, 200),
            ("bedtime_lead", 0, 120),
            ("upcoming", 0, 1440),
            ("interval_work", 5, 3600),
            ("interval_rest", 0, 3600),
            ("interval_rounds", 1, 99),
            ("night_bright", 1, 100),
            ("ha_lead", 1, 120),
        ];
        let ints: Vec<&str> = SETTINGS
            .iter()
            .filter(|s| matches!(s.kind, SettingKind::Int { .. }))
            .map(|s| s.key)
            .collect();
        assert_eq!(ints, ranges.map(|r| r.0));
        for (k, lo, hi) in ranges {
            assert_eq!(check(k, &json!(lo)), Ok(json!(lo)), "{k}");
            assert_eq!(check(k, &json!(hi)), Ok(json!(hi)), "{k}");
            assert_eq!(
                check(k, &json!(lo - 1)),
                Err(SettingError::OutOfRange),
                "{k}"
            );
            assert_eq!(
                check(k, &json!(hi + 1)),
                Err(SettingError::OutOfRange),
                "{k}"
            );
            assert_eq!(check(k, &json!("5")), Err(SettingError::WrongKind), "{k}");
            assert_eq!(check(k, &json!(5.5)), Err(SettingError::WrongKind), "{k}");
            // from elsewhere: brought into range, as 0.20.4
            assert_eq!(accept(k, &json!(lo - 1)), Some(json!(lo)), "{k}");
            assert_eq!(accept(k, &json!(hi + 1000)), Some(json!(hi)), "{k}");
            assert_eq!(accept(k, &json!(true)), None, "{k}");
        }
    }

    #[test]
    fn switches_accept_only_true_or_false() {
        for s in SETTINGS
            .iter()
            .filter(|s| matches!(s.kind, SettingKind::Bool(_)))
        {
            assert_eq!(check(s.key, &json!(true)), Ok(json!(true)));
            assert_eq!(check(s.key, &json!("true")), Err(SettingError::WrongKind));
            assert_eq!(accept(s.key, &json!(1)), None);
        }
    }

    #[test]
    fn every_text_setting_accepts_and_refuses() {
        let cases: [(&str, &[&str], &[&str]); 21] = [
            (
                "volume_buttons",
                &["snooze", "stop", "volume"],
                &["", "loud"],
            ),
            ("stop_by", &["swipe", "tap"], &["slide"]),
            ("flip", &["off", "snooze", "stop"], &["on"]),
            ("shake", &["off", "snooze"], &["stop"]),
            (
                "vibration",
                &["pulse", "heartbeat", "long", "rapid", "rising"],
                &["earthquake", ""],
            ),
            ("challenge", &["off", "type", "shake"], &["maths"]),
            ("ha", &["off", "server", "direct"], &["on"]),
            (
                "tab",
                &["alarms", "world", "timer", "stopwatch"],
                &["settings"],
            ),
            (
                "paused_until",
                &["", "2027-01-02"],
                &["2027-02-30", "tomorrow"],
            ),
            (
                "weather_lat",
                &["", "-35.23", "90", "-90"],
                &["90.1", "north", "NaN"],
            ),
            ("weather_lon", &["", "149.2", "-180"], &["180.5", "inf"]),
            (
                "ha_lights",
                &["", "light.bed, scene.wake_up", "light.a,"],
                &["lock.door", "light.A"],
            ),
            ("readout_voice", &["en-au-x-aua-local"], &["a\nb"]),
            ("readout_name", &["Declan"], &["\u{7}"]),
            (
                "weather_place",
                &["Canberra, Australian Capital Territory"],
                &["x\t"],
            ),
            (
                "alarm_sound",
                &["", "content://a", "plentymusic:liked"],
                &["https://a", " content://a"],
            ),
            (
                "timer_sound",
                &["", "content://a"],
                &["plentymusic:liked", "file:///sdcard/a"],
            ),
            ("alarm_sound_name", &["Bell"], &["\u{1}"]),
            ("timer_sound_name", &["Ding"], &["\u{1}"]),
            ("holidays_name", &["Holidays in Australia"], &["\u{1}"]),
            (
                "ha_address",
                &["http://homeassistant.local:8123"],
                &["a\u{0}"],
            ),
        ];
        for (k, ok, bad) in cases {
            for v in ok {
                assert_eq!(check(k, &json!(v)), Ok(json!(v)), "{k} {v}");
                assert_eq!(accept(k, &json!(v)), Some(json!(v)), "{k} {v}");
            }
            for v in bad {
                assert_eq!(
                    check(k, &json!(v)),
                    Err(SettingError::NotAllowed),
                    "{k} {v:?}"
                );
                assert_eq!(accept(k, &json!(v)), None, "{k} {v:?}");
            }
            assert_eq!(check(k, &json!(3)), Err(SettingError::WrongKind));
        }
        let long_lights = (0..21)
            .map(|n| format!("light.l{n}"))
            .collect::<Vec<_>>()
            .join(",");
        assert_eq!(
            check("ha_lights", &json!(long_lights)),
            Err(SettingError::NotAllowed)
        );
        assert_eq!(
            check("readout_name", &json!("a".repeat(41))),
            Err(SettingError::NotAllowed)
        );
        assert_eq!(
            check("readout_name", &json!("a".repeat(40))),
            Ok(json!("a".repeat(40)))
        );
        assert_eq!(check("holidays_calendar", &json!(12)), Ok(json!(12)));
        assert_eq!(
            check("holidays_calendar", &json!("12")),
            Err(SettingError::WrongKind)
        );
        assert_eq!(check("nonsense", &json!(1)), Err(SettingError::Unknown));
        assert_eq!(accept("nonsense", &json!(1)), None);
    }

    #[test]
    fn stays_on_this_phone_agrees_with_phone_only() {
        let mut said: Vec<&str> = STAYS_PARTS
            .iter()
            .flat_map(|(_, keys)| keys.iter().copied())
            .collect();
        said.extend(STAYS_UNSAID);
        said.sort_unstable();
        let mut phone = PHONE_ONLY.to_vec();
        phone.sort_unstable();
        assert_eq!(said, phone);
        for k in PHONE_ONLY {
            assert!(find(k).is_some(), "{k}");
        }
        assert_eq!(
            stays_on_phone_note(),
            "Stays on this phone, never sent: alarm and timer sounds, the holidays calendar, the Home Assistant \
             address and token, and anything ringing right now."
        );
    }

    #[test]
    fn secrets() {
        for s in [
            "ha_token",
            "app_pin",
            "boxKey",
            "ha_url",
            "lockpin",
            "ha_address",
            "server_name",
        ] {
            assert!(is_secret(s), "{s}");
        }
        for s in SETTINGS
            .iter()
            .map(|s| s.key)
            .filter(|k| *k != "ha_address")
        {
            assert!(!is_secret(s), "{s}");
        }
        assert!(!is_secret("shopping_tab"));
    }

    #[test]
    fn the_settings_on_this_phone() {
        let mut s = Settings::new();
        assert_eq!(s.int("snooze"), 10);
        assert!(s.bool("louder"));
        assert_eq!(s.text("stop_by"), "swipe");
        assert_eq!(s.int("holidays_calendar"), -1);
        assert_eq!(s.set("snooze", &json!(61)), Err(SettingError::OutOfRange));
        assert_eq!(s.int("snooze"), 10);
        assert_eq!(s.set("snooze", &json!(5)), Ok(()));
        assert_eq!(s.int("snooze"), 5);
        s.set("alarm_sound", &json!("content://x")).ok();
        s.set("tab", &json!("world")).ok();
        s.set("vibration", &json!("rising")).ok();
        assert_eq!(s.vibration(), crate::vibes::Vibe::Rising);
        // the snapshot leaves out this phone's own, sorted
        assert_eq!(
            Value::Object(s.snapshot()),
            json!({"snooze": 5, "vibration": "rising"})
        );
        s.reset_all();
        assert_eq!(
            Value::Object(s.values().clone()),
            json!({"alarm_sound": "content://x", "tab": "world"})
        );
        s.reset("tab");
        assert_eq!(s.text("tab"), "alarms");
        assert_eq!(s.get("upcoming"), Some(json!(120)));
        assert_eq!(s.get("nope"), None);
        assert_eq!(s.int("louder"), 0);
        assert!(!s.bool("snooze"));
        assert_eq!(s.text("snooze"), "");
    }

    #[test]
    fn from_another_phone() {
        let mut s = Settings::new();
        s.set("alarm_sound", &json!("content://mine")).ok();
        let incoming = json!({
            "snooze": 500, "louder": "yes", "alarm_sound": "content://theirs", "tab": "world", "ha_token": "abc",
            "flip": "stop", "made_up": 1, "challenge": "maths"
        });
        let n = s.apply(incoming.as_object().unwrap_or(&Map::new()));
        assert_eq!(n, 2);
        assert_eq!(s.int("snooze"), 60);
        assert_eq!(s.text("flip"), "stop");
        assert_eq!(s.text("alarm_sound"), "content://mine");
        assert_eq!(s.text("tab"), "alarms");
        assert_eq!(s.text("challenge"), "off");
    }

    #[test]
    fn taking_over_0_20_4s_settings() {
        let old = json!({"pattern": "heartbeat", "snooze": 15, "holidays_calendar": 7, "junk": true, "night_bright": 0});
        let s = Settings::from_map(old.as_object().unwrap_or(&Map::new()));
        assert_eq!(s.text("vibration"), "heartbeat");
        assert_eq!(s.int("snooze"), 15);
        assert_eq!(s.int("holidays_calendar"), 7);
        assert_eq!(s.int("night_bright"), 1);
        assert!(!s.values().contains_key("junk"));
        let newer = json!({"pattern": "heartbeat", "vibration": "long"});
        assert_eq!(
            Settings::from_map(newer.as_object().unwrap_or(&Map::new())).text("vibration"),
            "long"
        );
    }
}
