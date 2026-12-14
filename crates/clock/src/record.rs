//! The records Clock keeps and syncs, exactly as 0.20.4's `ClockStore` writes them (the handover's §9): kinds
//! `alarm`, `timer` (a saved timer), `city`, `group`, `laps` (a saved stopwatch time) and `settings`.
//!
//! Reading a record checks every field the way 0.20.4 did (a bad value becomes the default, never an error), keeps
//! fields this version doesn't know (so a newer phone's data isn't lost on the way through), and treats a null as
//! "no value" (null clears a field back to its default).

use std::collections::BTreeSet;

use serde_json::{Map, Value};

use crate::json::{opt_bool, opt_i32, opt_i64, opt_str, take, value_i64};

/// The longest label kept (an alarm's, a timer's, a city's or a group's name).
pub const MAX_LABEL: usize = 100;
/// The most laps a saved time keeps.
pub const MAX_LAPS: usize = 1000;
/// An alarm's `type` for a standard alarm.
pub const STANDARD: &str = "standard";
/// An alarm's `type` for a wake-up alarm.
pub const WAKE: &str = "wake";
/// "As in Settings", for an alarm's `challenge`, `awake` and `readout`.
pub const DEFAULT: &str = "default";
/// Plenty Music's sounds start with this.
pub const MUSIC_PREFIX: &str = "plentymusic:";
/// The recycle bin's kind for Clock's things.
pub const BIN: &str = "clock";

/// The kind of a record, as its `kind` field says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    /// `alarm`
    Alarm,
    /// `timer`: a saved timer
    Timer,
    /// `city`: a world clock
    City,
    /// `group`: alarms turned on and off together
    Group,
    /// `laps`: a saved stopwatch time
    Laps,
    /// `settings`: Clock's settings, for your other phones
    Settings,
}

impl Kind {
    /// Every kind.
    pub const ALL: [Kind; 6] = [
        Kind::Alarm,
        Kind::Timer,
        Kind::City,
        Kind::Group,
        Kind::Laps,
        Kind::Settings,
    ];

    /// The `kind` field's value.
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Alarm => "alarm",
            Kind::Timer => "timer",
            Kind::City => "city",
            Kind::Group => "group",
            Kind::Laps => "laps",
            Kind::Settings => "settings",
        }
    }

    /// The kind a `kind` field names, if Clock has it.
    pub fn parse(s: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.as_str() == s)
    }
}

/// An alarm. `days`: 1 (Monday) to 7 (Sunday); none means once.
#[derive(Debug, Clone, PartialEq)]
pub struct Alarm {
    /// 0 to 23.
    pub hour: i8,
    /// 0 to 59.
    pub minute: i8,
    /// 1 Monday ... 7 Sunday; empty: once.
    pub days: BTreeSet<i8>,
    /// Up to 100 characters.
    pub label: String,
    /// On or off.
    pub on: bool,
    /// A sound's address, or "" for the sound in Settings.
    pub sound: String,
    /// That sound's name.
    pub sound_name: String,
    /// Vibrates as it rings.
    pub vibrate: bool,
    /// Snooze minutes; 0 uses Settings'.
    pub snooze: i64,
    /// When it was set (ms): a one-off rings at the next time after this.
    pub set_at: i64,
    /// Skip the next ring: no ring before this (ms; 0 none).
    pub skip_until: i64,
    /// [`STANDARD`] or [`WAKE`].
    pub kind: String,
    /// Wake-up alarms: the sleep wanted, 60 to 960 minutes.
    pub sleep_minutes: i64,
    /// Wake-up alarms: a bedtime reminder.
    pub bedtime: bool,
    /// A one-off on a set date ("2026-12-19"), or "".
    pub date: String,
    /// The id of the group it's in, or "".
    pub group: String,
    /// Prove you're awake: [`DEFAULT`], "off", "type" or "shake".
    pub challenge: String,
    /// Are you awake?: [`DEFAULT`], "off" or "on".
    pub awake: String,
    /// The morning read-out: [`DEFAULT`], "off" or "on".
    pub readout: String,
    /// Doesn't ring on public holidays.
    pub holidays: bool,
    /// Home Assistant's wake-up lights before it rings.
    pub lights: bool,
    /// The vibration pattern ("" for Settings').
    pub pattern: String,
    /// A Home Assistant entity started as it rings, or "".
    pub scene: String,
    /// That entity's name.
    pub scene_name: String,
    /// Fields this version doesn't know, kept as they came.
    pub extra: Map<String, Value>,
}

impl Alarm {
    /// A new alarm with 0.20.4's defaults (7:00, once, on), set at `now_ms`.
    pub fn new(now_ms: i64) -> Self {
        Alarm {
            hour: 7,
            minute: 0,
            days: BTreeSet::new(),
            label: String::new(),
            on: true,
            sound: String::new(),
            sound_name: String::new(),
            vibrate: true,
            snooze: 0,
            set_at: now_ms,
            skip_until: 0,
            kind: STANDARD.to_string(),
            sleep_minutes: 480,
            bedtime: true,
            date: String::new(),
            group: String::new(),
            challenge: DEFAULT.to_string(),
            awake: DEFAULT.to_string(),
            readout: DEFAULT.to_string(),
            holidays: false,
            lights: true,
            pattern: String::new(),
            scene: String::new(),
            scene_name: String::new(),
            extra: Map::new(),
        }
    }

    /// A wake-up alarm (not a standard one).
    pub fn is_wake(&self) -> bool {
        self.kind == WAKE
    }
}

/// A saved timer.
#[derive(Debug, Clone, PartialEq)]
pub struct TimerPreset {
    /// Its name, or "".
    pub label: String,
    /// 1 second to 100 hours.
    pub seconds: i64,
    /// Where it sits among the saved timers.
    pub order: i64,
    /// Starts again by itself each time it rings.
    pub repeat: bool,
    /// Its own sound, or "" (never Plenty Music).
    pub sound: String,
    /// That sound's name.
    pub sound_name: String,
    /// Fields this version doesn't know.
    pub extra: Map<String, Value>,
}

impl TimerPreset {
    /// A saved timer of `seconds`.
    pub fn new(seconds: i64, label: &str, order: i64) -> Self {
        TimerPreset {
            label: label.to_string(),
            seconds,
            order,
            repeat: false,
            sound: String::new(),
            sound_name: String::new(),
            extra: Map::new(),
        }
    }
}

/// A world clock.
#[derive(Debug, Clone, PartialEq)]
pub struct City {
    /// An IANA time zone ("Australia/Brisbane").
    pub zone: String,
    /// Its name.
    pub name: String,
    /// Where it sits on World.
    pub order: i64,
    /// Fields this version doesn't know.
    pub extra: Map<String, Value>,
}

/// A set of alarms turned on and off together.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    /// Its name (never empty).
    pub name: String,
    /// On or off.
    pub on: bool,
    /// Where it sits.
    pub order: i64,
    /// Fields this version doesn't know.
    pub extra: Map<String, Value>,
}

/// A saved stopwatch time. `laps`: the time at each lap from the start, in ms.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedTime {
    /// Its name ("Morning run").
    pub name: String,
    /// The whole time, ms.
    pub total: i64,
    /// The time at each lap, from the start, ms.
    pub laps: Vec<i64>,
    /// When it was saved (ms).
    pub at: i64,
    /// Fields this version doesn't know.
    pub extra: Map<String, Value>,
}

/// Clock's settings as one phone last sent them.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsRecord {
    /// The settings (see [`crate::settings`]).
    pub values: Map<String, Value>,
    /// When they changed (ms).
    pub changed: i64,
    /// Fields this version doesn't know.
    pub extra: Map<String, Value>,
}

/// What a record holds. (Alarms are most of what's kept, so they aren't boxed.)
#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::large_enum_variant)]
pub enum Item {
    /// An alarm.
    Alarm(Alarm),
    /// A saved timer.
    Timer(TimerPreset),
    /// A world clock.
    City(City),
    /// An alarm group.
    Group(Group),
    /// A saved stopwatch time.
    Laps(SavedTime),
    /// The settings copy.
    Settings(SettingsRecord),
}

impl Item {
    /// Its kind.
    pub fn kind(&self) -> Kind {
        match self {
            Item::Alarm(_) => Kind::Alarm,
            Item::Timer(_) => Kind::Timer,
            Item::City(_) => Kind::City,
            Item::Group(_) => Kind::Group,
            Item::Laps(_) => Kind::Laps,
            Item::Settings(_) => Kind::Settings,
        }
    }
}

/// One thing Clock keeps: its id, what Plenty Connect needs, and what it holds.
#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    /// Its id (it starts with the device prefix once it's on a server).
    pub id: String,
    /// The server's revision (0: never sent).
    pub rev: i64,
    /// Changed here since the last sync.
    pub dirty: bool,
    /// Deleted (waiting to tell the server).
    pub deleted: bool,
    /// What it holds.
    pub item: Item,
}

impl Record {
    /// A new record, not yet sent.
    pub fn new(id: &str, item: Item) -> Self {
        Record {
            id: id.to_string(),
            rev: 0,
            dirty: true,
            deleted: false,
            item,
        }
    }

    /// Its kind.
    pub fn kind(&self) -> Kind {
        self.item.kind()
    }

    /// Read from its JSON (the store's file, a backup or the server), with its own `id`. `None` if it has no id,
    /// isn't one of Clock's kinds, or can't be used (a group with no name, a city in a time zone not known).
    pub fn from_json(v: &Value, now_ms: i64) -> Option<Record> {
        let id = v.as_object().and_then(|o| opt_str(o, "id"))?;
        Record::from_json_with_id(v, &id, now_ms)
    }

    /// [`Record::from_json`] with the id given apart (the server's).
    pub fn from_json_with_id(v: &Value, id: &str, now_ms: i64) -> Option<Record> {
        if id.is_empty() {
            return None;
        }
        let o = v.as_object()?;
        let item = item_from_json(o, now_ms)?;
        Some(Record {
            id: id.to_string(),
            rev: opt_i64(o, "rev").unwrap_or(0),
            dirty: opt_bool(o, "dirty").unwrap_or(false),
            deleted: opt_bool(o, "deleted").unwrap_or(false),
            item,
        })
    }

    /// Its JSON: the data, then `id`, then (with `meta`) `rev`, `dirty` and `deleted`, as 0.20.4 wrote it.
    pub fn to_json(&self, meta: bool) -> Value {
        let mut o = data(&self.item);
        o.insert("id".into(), Value::from(self.id.clone()));
        if meta {
            o.insert("rev".into(), Value::from(self.rev));
            o.insert("dirty".into(), Value::from(self.dirty));
            o.insert("deleted".into(), Value::from(self.deleted));
        }
        Value::Object(o)
    }
}

/// The fields each kind knows (and the record's own), so the rest are kept as extras.
fn known(kind: Kind) -> &'static [&'static str] {
    match kind {
        Kind::Alarm => &[
            "hour",
            "minute",
            "days",
            "label",
            "on",
            "sound",
            "soundName",
            "vibrate",
            "snooze",
            "setAt",
            "skipUntil",
            "type",
            "sleepMinutes",
            "bedtime",
            "date",
            "group",
            "challenge",
            "awake",
            "readout",
            "holidays",
            "lights",
            "pattern",
            "scene",
            "sceneName",
        ],
        Kind::Timer => &["label", "seconds", "order", "repeat", "sound", "soundName"],
        Kind::City => &["zone", "name", "order"],
        Kind::Group => &["name", "on", "order"],
        Kind::Laps => &["name", "total", "laps", "at"],
        Kind::Settings => &["values", "changed"],
    }
}

const META: [&str; 5] = ["kind", "id", "rev", "dirty", "deleted"];

fn extras(o: &Map<String, Value>, kind: Kind) -> Map<String, Value> {
    let k = known(kind);
    o.iter()
        .filter(|(key, v)| {
            !v.is_null() && !META.contains(&key.as_str()) && !k.contains(&key.as_str())
        })
        .map(|(key, v)| (key.clone(), v.clone()))
        .collect()
}

fn one_of(v: Option<String>, allowed: &[&str], default: &str) -> String {
    v.filter(|s| allowed.contains(&s.as_str()))
        .unwrap_or_else(|| default.to_string())
}

/// What a record holds, checked as 0.20.4's `ClockStore.fromJson` did.
pub fn item_from_json(o: &Map<String, Value>, now_ms: i64) -> Option<Item> {
    let kind = Kind::parse(&opt_str(o, "kind")?)?;
    let text = |k: &str| opt_str(o, k).unwrap_or_default();
    let int = |k: &str, d: i64| opt_i32(o, k).unwrap_or(d);
    let item = match kind {
        Kind::Alarm => {
            let days = o
                .get("days")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .map(|d| value_i64(d).unwrap_or(0))
                        .filter(|d| (1..=7).contains(d))
                        .filter_map(|d| i8::try_from(d).ok())
                        .collect()
                })
                .unwrap_or_default();
            let scene_raw = text("scene");
            let scene_ok = ok_entity(&scene_raw);
            let date = text("date");
            let pattern = text("pattern");
            Item::Alarm(Alarm {
                hour: i8::try_from(int("hour", 7).clamp(0, 23)).unwrap_or(7),
                minute: i8::try_from(int("minute", 0).clamp(0, 59)).unwrap_or(0),
                days,
                label: take(&text("label"), MAX_LABEL),
                on: opt_bool(o, "on").unwrap_or(true),
                sound: safe_sound(&text("sound")),
                sound_name: take(&text("soundName"), MAX_LABEL),
                vibrate: opt_bool(o, "vibrate").unwrap_or(true),
                snooze: int("snooze", 0).clamp(0, 60),
                set_at: opt_i64(o, "setAt").unwrap_or(now_ms),
                skip_until: opt_i64(o, "skipUntil").unwrap_or(0),
                kind: one_of(opt_str(o, "type"), &[WAKE], STANDARD),
                sleep_minutes: int("sleepMinutes", 480).clamp(60, 16 * 60),
                bedtime: opt_bool(o, "bedtime").unwrap_or(true),
                date: if ok_date(&date) { date } else { String::new() },
                group: take(&text("group"), MAX_LABEL),
                challenge: one_of(
                    opt_str(o, "challenge"),
                    &[DEFAULT, "off", "type", "shake"],
                    DEFAULT,
                ),
                awake: one_of(opt_str(o, "awake"), &[DEFAULT, "off", "on"], DEFAULT),
                readout: one_of(opt_str(o, "readout"), &[DEFAULT, "off", "on"], DEFAULT),
                holidays: opt_bool(o, "holidays").unwrap_or(false),
                lights: opt_bool(o, "lights").unwrap_or(true),
                pattern: if pattern.is_empty() || crate::vibes::Vibe::parse(&pattern).is_some() {
                    pattern
                } else {
                    String::new()
                },
                scene: if scene_ok { scene_raw } else { String::new() },
                scene_name: if scene_ok {
                    take(&text("sceneName"), MAX_LABEL)
                } else {
                    String::new()
                },
                extra: extras(o, kind),
            })
        }
        Kind::Timer => {
            let sound = safe_sound(&text("sound"));
            Item::Timer(TimerPreset {
                label: take(&text("label"), MAX_LABEL),
                seconds: int("seconds", 300).clamp(1, 100 * 3600),
                order: int("order", 0),
                repeat: opt_bool(o, "repeat").unwrap_or(false),
                sound: if is_music(&sound) {
                    String::new()
                } else {
                    sound
                },
                sound_name: take(&text("soundName"), MAX_LABEL),
                extra: extras(o, kind),
            })
        }
        Kind::Group => {
            let name = take(text("name").trim(), MAX_LABEL);
            if name.is_empty() {
                return None;
            }
            Item::Group(Group {
                name,
                on: opt_bool(o, "on").unwrap_or(true),
                order: int("order", 0),
                extra: extras(o, kind),
            })
        }
        Kind::Laps => Item::Laps(SavedTime {
            name: take(&text("name"), MAX_LABEL),
            total: opt_i64(o, "total").unwrap_or(0).max(0),
            laps: o
                .get("laps")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .take(MAX_LAPS)
                        .map(|l| value_i64(l).unwrap_or(0))
                        .filter(|l| *l >= 0)
                        .collect()
                })
                .unwrap_or_default(),
            at: opt_i64(o, "at").unwrap_or(now_ms),
            extra: extras(o, kind),
        }),
        Kind::Settings => Item::Settings(SettingsRecord {
            values: o
                .get("values")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default(),
            changed: opt_i64(o, "changed").unwrap_or(0),
            extra: extras(o, kind),
        }),
        Kind::City => {
            let zone = text("zone");
            // a time zone this phone knows, or it's left out (a bad one would stop World from drawing)
            if zone.is_empty() || !crate::world::zone_known(&zone) {
                return None;
            }
            let name = take(&text("name"), MAX_LABEL);
            Item::City(City {
                name: if name.is_empty() {
                    crate::world::city_name(&zone)
                } else {
                    name
                },
                zone,
                order: int("order", 0),
                extra: extras(o, kind),
            })
        }
    };
    Some(item)
}

/// A record's data as 0.20.4 wrote it (its fields in the same order), then the fields kept from elsewhere.
pub fn data(item: &Item) -> Map<String, Value> {
    let mut o = Map::new();
    let mut put = |k: &str, v: Value| {
        o.insert(k.to_string(), v);
    };
    put("kind", Value::from(item.kind().as_str()));
    let extra = match item {
        Item::Alarm(a) => {
            put("hour", Value::from(a.hour));
            put("minute", Value::from(a.minute));
            put(
                "days",
                Value::Array(a.days.iter().map(|d| Value::from(*d)).collect()),
            );
            put("label", Value::from(a.label.clone()));
            put("on", Value::from(a.on));
            put("sound", Value::from(a.sound.clone()));
            put("soundName", Value::from(a.sound_name.clone()));
            put("vibrate", Value::from(a.vibrate));
            put("snooze", Value::from(a.snooze));
            put("setAt", Value::from(a.set_at));
            put("skipUntil", Value::from(a.skip_until));
            put("type", Value::from(a.kind.clone()));
            put("sleepMinutes", Value::from(a.sleep_minutes));
            put("bedtime", Value::from(a.bedtime));
            put("date", Value::from(a.date.clone()));
            put("group", Value::from(a.group.clone()));
            put("challenge", Value::from(a.challenge.clone()));
            put("awake", Value::from(a.awake.clone()));
            put("readout", Value::from(a.readout.clone()));
            put("holidays", Value::from(a.holidays));
            put("lights", Value::from(a.lights));
            put("pattern", Value::from(a.pattern.clone()));
            put("scene", Value::from(a.scene.clone()));
            put("sceneName", Value::from(a.scene_name.clone()));
            &a.extra
        }
        Item::Timer(t) => {
            put("label", Value::from(t.label.clone()));
            put("seconds", Value::from(t.seconds));
            put("order", Value::from(t.order));
            put("repeat", Value::from(t.repeat));
            put("sound", Value::from(t.sound.clone()));
            put("soundName", Value::from(t.sound_name.clone()));
            &t.extra
        }
        Item::City(c) => {
            put("zone", Value::from(c.zone.clone()));
            put("name", Value::from(c.name.clone()));
            put("order", Value::from(c.order));
            &c.extra
        }
        Item::Group(g) => {
            put("name", Value::from(g.name.clone()));
            put("on", Value::from(g.on));
            put("order", Value::from(g.order));
            &g.extra
        }
        Item::Laps(l) => {
            put("name", Value::from(l.name.clone()));
            put("total", Value::from(l.total));
            put(
                "laps",
                Value::Array(l.laps.iter().map(|x| Value::from(*x)).collect()),
            );
            put("at", Value::from(l.at));
            &l.extra
        }
        Item::Settings(s) => {
            put("values", Value::Object(s.values.clone()));
            put("changed", Value::from(s.changed));
            &s.extra
        }
    };
    for (k, v) in extra {
        if !o.contains_key(k) {
            o.insert(k.clone(), v.clone());
        }
    }
    o
}

/// The same thing, as 0.20.4 matched them (so a backup brought in twice isn't doubled): an alarm with the same
/// time, days and label; a saved timer of the same length and label; a city in the same time zone; a group of the
/// same name (any case); a saved time with the same name, total and time saved.
pub fn same_thing(a: &Item, b: &Item) -> bool {
    match (a, b) {
        (Item::Alarm(x), Item::Alarm(y)) => {
            x.hour == y.hour
                && x.minute == y.minute
                && x.days == y.days
                && x.label.trim() == y.label.trim()
        }
        (Item::Timer(x), Item::Timer(y)) => {
            x.seconds == y.seconds && x.label.trim() == y.label.trim()
        }
        (Item::City(x), Item::City(y)) => x.zone == y.zone,
        (Item::Group(x), Item::Group(y)) => {
            x.name.trim().to_lowercase() == y.name.trim().to_lowercase()
        }
        (Item::Laps(x), Item::Laps(y)) => x.name == y.name && x.total == y.total && x.at == y.at,
        _ => false,
    }
}

/// A sound from a backup or another phone, as Clock can use it: a sound on the phone (`content://` or
/// `android.resource://`), one of Android's own ringtone files (`file:///system/media/…`), or Plenty Music
/// (`plentymusic:…`). Anything else (a web address, some app's file) becomes "" (the usual sound).
pub fn safe_sound(sound: &str) -> String {
    let s = sound.trim();
    if s.is_empty() || s.chars().count() > 2000 {
        return String::new();
    }
    let ok = s.starts_with("content://")
        || s.starts_with("android.resource://")
        || s.starts_with(MUSIC_PREFIX)
        || (s.starts_with("file:///system/media/") && !s.contains(".."));
    if ok {
        s.to_string()
    } else {
        String::new()
    }
}

/// A Plenty Music sound.
pub fn is_music(sound: &str) -> bool {
    sound.starts_with(MUSIC_PREFIX)
}

/// A Home Assistant light, scene, script or switch (`^(light|scene|script|switch)\.[a-z0-9_]{1,200}$`), or "".
pub fn ok_entity(e: &str) -> bool {
    if e.is_empty() {
        return true;
    }
    let Some((domain, name)) = e.split_once('.') else {
        return false;
    };
    ["light", "scene", "script", "switch"].contains(&domain)
        && (1..=200).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

/// A date like `2026-12-19` (a real day).
pub fn ok_date(d: &str) -> bool {
    parse_date(d).is_some()
}

/// A `YYYY-MM-DD` date, if it's a real day.
pub fn parse_date(d: &str) -> Option<jiff::civil::Date> {
    let b = d.as_bytes();
    if b.len() != 10 || b.get(4) != Some(&b'-') || b.get(7) != Some(&b'-') {
        return None;
    }
    let num = |r: std::ops::Range<usize>| -> Option<i16> {
        let s = d.get(r)?;
        if !s.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        s.parse().ok()
    };
    let (y, m, day) = (num(0..4)?, num(5..7)?, num(8..10)?);
    jiff::civil::Date::new(y, i8::try_from(m).ok()?, i8::try_from(day).ok()?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const NOW: i64 = 1_765_000_000_000;

    fn alarm_of(v: Value) -> Alarm {
        match Record::from_json(&v, NOW).map(|r| r.item) {
            Some(Item::Alarm(a)) => a,
            other => {
                panic!("not an alarm: {other:?}");
            }
        }
    }

    #[test]
    fn an_alarm_through_json() {
        let mut a = Alarm::new(5);
        a.kind = WAKE.into();
        a.sleep_minutes = 450;
        a.bedtime = false;
        a.date = "2026-12-19".into();
        a.group = "g".into();
        a.challenge = "type".into();
        a.awake = "on".into();
        a.readout = "off".into();
        a.holidays = true;
        a.lights = false;
        a.pattern = "heartbeat".into();
        a.days = [1, 3, 5].into_iter().collect();
        a.scene = "scene.wake_up".into();
        a.scene_name = "Wake up".into();
        let r = Record::new("x", Item::Alarm(a));
        let back = Record::from_json(&r.to_json(true), NOW);
        assert_eq!(back.as_ref(), Some(&r));
    }

    #[test]
    fn fields_in_0_20_4_order() {
        let r = Record::new("x", Item::Alarm(Alarm::new(5)));
        let v = r.to_json(true);
        let keys: Vec<&str> = v
            .as_object()
            .map(|o| o.keys().map(String::as_str).collect())
            .unwrap_or_default();
        assert_eq!(
            keys,
            [
                "kind",
                "hour",
                "minute",
                "days",
                "label",
                "on",
                "sound",
                "soundName",
                "vibrate",
                "snooze",
                "setAt",
                "skipUntil",
                "type",
                "sleepMinutes",
                "bedtime",
                "date",
                "group",
                "challenge",
                "awake",
                "readout",
                "holidays",
                "lights",
                "pattern",
                "scene",
                "sceneName",
                "id",
                "rev",
                "dirty",
                "deleted"
            ]
        );
    }

    #[test]
    fn old_alarms_read_with_the_defaults() {
        let a = alarm_of(json!({"kind": "alarm", "id": "old", "hour": 7, "minute": 15}));
        assert_eq!(a.kind, STANDARD);
        assert_eq!(a.challenge, DEFAULT);
        assert_eq!(a.date, "");
        assert!(!a.holidays);
        assert!(a.on && a.vibrate && a.bedtime && a.lights);
        assert_eq!(a.set_at, NOW);
        assert_eq!(a.sleep_minutes, 480);
    }

    #[test]
    fn bad_values_are_cleaned_up() {
        let a = alarm_of(json!({
            "kind": "alarm", "id": "bad", "type": "nap", "challenge": "maths", "date": "next tuesday",
            "pattern": "earthquake", "sleepMinutes": 5, "hour": 30, "minute": -4, "days": [0, 1, 8, "3", 7.0],
            "label": "x".repeat(150), "sound": "https://example.com/a.mp3", "scene": "lock.front_door",
            "sceneName": "Front door", "snooze": 999, "awake": "maybe"
        }));
        assert_eq!(a.kind, STANDARD);
        assert_eq!(a.challenge, DEFAULT);
        assert_eq!(a.awake, DEFAULT);
        assert_eq!(a.date, "");
        assert_eq!(a.pattern, "");
        assert_eq!(a.sleep_minutes, 60);
        assert_eq!((a.hour, a.minute), (23, 0));
        assert_eq!(a.days.into_iter().collect::<Vec<_>>(), vec![1, 3, 7]);
        assert_eq!(a.label.chars().count(), 100);
        assert_eq!(a.sound, "");
        assert_eq!(a.scene, "");
        assert_eq!(a.scene_name, "");
        assert_eq!(a.snooze, 60);
    }

    #[test]
    fn unknown_fields_are_kept_and_null_clears() {
        let v = json!({"kind": "alarm", "id": "a", "hour": 6, "label": null, "on": null, "future": {"x": 1},
                       "nothing": null});
        let r = Record::from_json(&v, NOW);
        let Some(Record {
            item: Item::Alarm(a),
            ..
        }) = &r
        else {
            panic!("not what was expected");
        };
        assert_eq!(a.label, "");
        assert!(a.on);
        assert_eq!(a.extra.get("future"), Some(&json!({"x": 1})));
        assert!(!a.extra.contains_key("nothing"));
        let out = r.map(|r| r.to_json(false)).unwrap_or_default();
        assert_eq!(out.get("future"), Some(&json!({"x": 1})));
        assert_eq!(out.get("nothing"), None);
    }

    #[test]
    fn other_kinds_through_json() {
        for v in [
            json!({"kind": "timer", "label": "Tablets", "seconds": 90, "order": 3, "repeat": true, "sound": "content://a",
                   "soundName": "Bell", "id": "p"}),
            json!({"kind": "city", "zone": "Europe/London", "name": "London", "order": 2, "id": "c"}),
            json!({"kind": "group", "name": "Night shift", "on": false, "order": 2, "id": "g"}),
            json!({"kind": "laps", "name": "Run", "total": 1000, "laps": [400, 1000], "at": 5, "id": "t"}),
            json!({"kind": "settings", "values": {"snooze": 5}, "changed": 9, "id": "s"}),
        ] {
            let r = Record::from_json(&v, NOW);
            assert_eq!(r.map(|r| r.to_json(false)), Some(v));
        }
    }

    #[test]
    fn things_that_cant_be_used_are_left_out() {
        for v in [
            json!({"kind": "group", "id": "g", "name": "  "}),
            json!({"kind": "city", "id": "c", "zone": "Mars/Olympus"}),
            json!({"kind": "city", "id": "c"}),
            json!({"kind": "rocket", "id": "r"}),
            json!({"kind": "alarm"}),
            json!({"kind": "alarm", "id": ""}),
            json!([1, 2]),
            json!("alarm"),
        ] {
            assert_eq!(Record::from_json(&v, NOW), None, "{v}");
        }
    }

    #[test]
    fn checks_on_the_other_kinds() {
        let t = Record::from_json(
            &json!({"kind": "timer", "id": "t", "seconds": 0, "sound": "plentymusic:liked"}),
            NOW,
        );
        let Some(Item::Timer(t)) = t.map(|r| r.item) else {
            panic!("not what was expected");
        };
        assert_eq!(t.seconds, 1);
        assert_eq!(t.sound, "");
        let c = Record::from_json(
            &json!({"kind": "city", "id": "c", "zone": "Australia/Lord_Howe"}),
            NOW,
        );
        let Some(Item::City(c)) = c.map(|r| r.item) else {
            panic!("not what was expected");
        };
        assert_eq!(c.name, "Lord Howe");
        let l = Record::from_json(
            &json!({"kind": "laps", "id": "l", "total": -5, "laps": [5, -1, "x", 7]}),
            NOW,
        );
        let Some(Item::Laps(l)) = l.map(|r| r.item) else {
            panic!("not what was expected");
        };
        assert_eq!(l.total, 0);
        assert_eq!(l.laps, vec![5, 0, 7]);
        assert_eq!(l.at, NOW);
    }

    #[test]
    fn sounds() {
        assert_eq!(
            safe_sound("content://media/internal/audio/media/12"),
            "content://media/internal/audio/media/12"
        );
        assert_eq!(
            safe_sound(" android.resource://org.x/raw/a "),
            "android.resource://org.x/raw/a"
        );
        assert_eq!(
            safe_sound("file:///system/media/audio/alarms/A.ogg"),
            "file:///system/media/audio/alarms/A.ogg"
        );
        assert_eq!(safe_sound("file:///system/media/../../data/x"), "");
        assert_eq!(safe_sound("file:///sdcard/a.mp3"), "");
        assert_eq!(
            safe_sound("plentymusic:playlist:12"),
            "plentymusic:playlist:12"
        );
        assert_eq!(safe_sound("https://example.com/a.mp3"), "");
        assert_eq!(safe_sound(&format!("content://{}", "a".repeat(2000))), "");
        assert_eq!(safe_sound(""), "");
    }

    #[test]
    fn home_assistant_entities() {
        for ok in [
            "",
            "light.bedroom",
            "scene.wake_up",
            "script.coffee_2",
            "switch.heater",
        ] {
            assert!(ok_entity(ok), "{ok}");
        }
        for bad in [
            "lock.front",
            "light.",
            "light.Bedroom",
            "light.bed room",
            "light",
            "scene.a.b",
            "light.bed-room",
        ] {
            assert!(!ok_entity(bad), "{bad}");
        }
        assert!(ok_entity(&format!("light.{}", "a".repeat(200))));
        assert!(!ok_entity(&format!("light.{}", "a".repeat(201))));
    }

    #[test]
    fn dates() {
        assert!(ok_date("2026-12-19"));
        assert!(ok_date("2028-02-29"));
        assert!(!ok_date("2027-02-29"));
        assert!(!ok_date("2026-13-01"));
        assert!(!ok_date("20261219"));
        assert!(!ok_date("2026-1-19"));
        assert!(!ok_date(""));
        assert!(!ok_date("+026-12-19"));
    }

    #[test]
    fn same_things() {
        let mut a = Alarm::new(1);
        a.label = "Work ".into();
        let mut b = Alarm::new(2);
        b.label = "Work".into();
        b.on = false;
        assert!(same_thing(&Item::Alarm(a.clone()), &Item::Alarm(b.clone())));
        b.days.insert(1);
        assert!(!same_thing(&Item::Alarm(a), &Item::Alarm(b)));
        let g = |n: &str| {
            Item::Group(Group {
                name: n.into(),
                on: true,
                order: 0,
                extra: Map::new(),
            })
        };
        assert!(same_thing(&g("Work"), &g("work ")));
        assert!(!same_thing(
            &g("Work"),
            &Item::Timer(TimerPreset::new(60, "Work", 0))
        ));
    }

    #[test]
    fn kinds() {
        for k in Kind::ALL {
            assert_eq!(Kind::parse(k.as_str()), Some(k));
        }
        assert_eq!(Kind::parse("Alarm"), None);
    }
}
