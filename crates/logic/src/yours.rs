//! Your data (the handover's §8.13): the Export everything file with Clock's parts ticked or not (Alarms and groups ·
//! Timers, saved timers and saved times · World clocks · Settings · Plenty Connect details), bringing one in (0.20.4's
//! files and new ones, both ways), and What's stored. Backups and Transfer between devices use the same file.
//!
//! The file is 0.20.4's: a `.plenty` zip with `data/plenty-clock-….json` (Clock's own file, `{"items":[…],
//! "settings":{…}}`), `settings.json` (each settings file's settings, typed: `{"plenty_clock": {"snooze": {"t": "i",
//! "v": 10}}}`), `connect.json` and `manifest.json`. The data part is always listed as `data` (so 0.20.4 reads it),
//! with the kinds ticked after it (`data:alarms`…). A lone `plenty-clock-….json` comes in too.

use std::collections::BTreeMap;
use std::io::Cursor;

use clock::record::{Kind, Record};
use clock::settings::Settings;
use plenty_backup::everything::{self, Entry, Info, Part};
use serde_json::{json, Map, Value};

use crate::keep::Binned;

/// The app's id in the file (without `.debug`).
pub const APP: &str = "org.plentysoftware.clock";
/// The file's kind in its name (0.20.4's `ClockData.kind`): `plenty-alarms-everything-2026-12-14.plenty`.
pub const KIND: &str = "alarms";
/// Clock's settings file's name in `settings.json`.
pub const SETTINGS_FILE: &str = "plenty_clock";
/// The shared settings' name in `settings.json`.
pub const PREFS: &str = "Prefs";

/// Clock's own data parts: (part id, its words' key, the kinds in it).
pub const DATA_PARTS: [(&str, &str, &[Kind]); 3] = [
    (
        "data:alarms",
        "clk_sends_alarms",
        &[Kind::Alarm, Kind::Group],
    ),
    (
        "data:timers",
        "clk_sends_timers",
        &[Kind::Timer, Kind::Laps],
    ),
    ("data:cities", "clk_sends_cities", &[Kind::City]),
];

/// Every part, in the page's order.
pub fn parts() -> Vec<String> {
    let mut v: Vec<String> = DATA_PARTS.iter().map(|p| p.0.to_string()).collect();
    v.push(everything::SETTINGS.into());
    v.push(everything::CONNECT.into());
    v
}

/// A part's words for its tick box.
pub fn part_words(id: &str) -> String {
    if let Some((_, key, _)) = DATA_PARTS.iter().find(|p| p.0 == id) {
        return crate::w(key);
    }
    match id {
        everything::SETTINGS => crate::w("plenty_everything_part_settings"),
        everything::CONNECT => crate::w("plenty_everything_part_connect"),
        _ => crate::fill("plenty_everything_part_data", &["Plenty Clock"]),
    }
}

fn kinds_of(parts: &[String]) -> Vec<Kind> {
    // a file from 0.20.4 says only `data`: everything
    if parts.iter().any(|p| p == everything::DATA)
        && !parts.iter().any(|p| p.starts_with(everything::PART))
    {
        return Kind::ALL.to_vec();
    }
    DATA_PARTS
        .iter()
        .filter(|p| parts.iter().any(|x| x == p.0))
        .flat_map(|p| p.2.iter().copied())
        .collect()
}

/// A value with its kind, as Export everything's settings part writes it.
pub fn typed(v: &Value) -> Option<Value> {
    let t = match v {
        Value::Bool(_) => "b",
        Value::Number(n) if n.is_i64() => {
            if n.as_i64().is_some_and(|x| i32::try_from(x).is_ok()) {
                "i"
            } else {
                "l"
            }
        }
        Value::Number(_) => "f",
        Value::String(_) => "s",
        Value::Array(_) => "set",
        _ => return None,
    };
    Some(json!({"t": t, "v": v}))
}

fn untyped(v: &Value) -> Value {
    match v {
        Value::Object(o) if o.contains_key("t") && o.contains_key("v") => {
            o.get("v").cloned().unwrap_or(Value::Null)
        }
        other => other.clone(),
    }
}

/// Clock's settings for a file: every one with its value or default, never this phone's own or a secret.
pub fn settings_values(s: &Settings) -> Map<String, Value> {
    let mut out = Map::new();
    for def in clock::settings::SETTINGS {
        if clock::settings::is_phone_only(def.key) || clock::settings::is_secret(def.key) {
            continue;
        }
        if let Some(v) = s.get(def.key) {
            out.insert(def.key.to_string(), v);
        }
    }
    out
}

/// What goes in a file.
pub struct ExportFrom<'a> {
    /// Every record.
    pub records: &'a [Record],
    /// Clock's settings.
    pub settings: &'a Settings,
    /// The shared settings (look, region), as plain values.
    pub prefs: &'a Map<String, Value>,
    /// The Plenty Connect details (`connect.json`), when there are any.
    pub connect: Option<Value>,
    /// The phone's local time now (for the data file's name).
    pub local: jiff::civil::DateTime,
    /// Now (ms).
    pub now: i64,
    /// This version.
    pub version: &'a str,
    /// What's in the recycle bin: it goes in with its kinds' data (Declan, 17 December 2026: every app's backup
    /// carries the bin).
    pub bin: Vec<Binned>,
}

/// The file with only the parts ticked; None when nothing could go in.
pub fn export(from: &ExportFrom<'_>, ticked: &[String]) -> Option<Vec<u8>> {
    let kinds = kinds_of(ticked);
    let mut parts: Vec<Part<'_>> = Vec::new();
    if !kinds.is_empty() {
        let chosen: Vec<Record> = from
            .records
            .iter()
            .filter(|r| kinds.contains(&r.kind()))
            .cloned()
            .collect();
        let mut v = clock::data::export_json(&chosen, from.settings);
        // the settings go in their own part, when ticked
        if let Some(o) = v.as_object_mut() {
            if !ticked.iter().any(|p| p == everything::SETTINGS) {
                o.remove("settings");
            }
            // the bin, in a list of its own that 0.20.4 leaves out: each thing with when it was deleted
            let bin: Vec<Value> = from
                .bin
                .iter()
                .filter(|b| kinds.contains(&b.record.kind()) && b.record.kind() != Kind::Settings)
                .map(|b| json!({"at": b.at, "item": b.record.to_json(false)}))
                .collect();
            if !bin.is_empty() {
                o.insert("bin".into(), Value::Array(bin));
            }
        }
        let name = format!("data/{}", clock::data::file_name(from.local));
        let bytes = serde_json::to_vec_pretty(&v).unwrap_or_default();
        let mut included: Vec<&str> = vec![everything::DATA];
        for p in DATA_PARTS {
            if ticked.iter().any(|x| x == p.0) {
                included.push(p.0);
            }
        }
        parts.push(Part::new(everything::DATA, &included, move || {
            Ok(Entry::bytes(&name, bytes))
        }));
    }
    if ticked.iter().any(|p| p == everything::SETTINGS) {
        let mut root = Map::new();
        let typed_map = |m: &Map<String, Value>| -> Value {
            Value::Object(
                m.iter()
                    .filter(|(k, _)| !clock::settings::is_secret(k))
                    .filter_map(|(k, v)| Some((k.clone(), typed(v)?)))
                    .collect(),
            )
        };
        root.insert(PREFS.into(), typed_map(from.prefs));
        root.insert(
            SETTINGS_FILE.into(),
            typed_map(&settings_values(from.settings)),
        );
        let bytes = serde_json::to_vec_pretty(&Value::Object(root)).unwrap_or_default();
        parts.push(Part::new(
            everything::SETTINGS,
            &[everything::SETTINGS],
            move || Ok(Entry::bytes("settings.json", bytes)),
        ));
    }
    if ticked.iter().any(|p| p == everything::CONNECT) {
        let bytes =
            serde_json::to_vec_pretty(&from.connect.clone().unwrap_or(json!({"joined": false})))
                .unwrap_or_default();
        parts.push(Part::new(
            everything::CONNECT,
            &[everything::CONNECT],
            move || Ok(Entry::bytes("connect.json", bytes)),
        ));
    }
    if parts.is_empty() {
        return None;
    }
    let info = Info {
        app: APP.into(),
        app_name: "Plenty Clock".into(),
        version: Some(from.version.into()),
        made: from.now,
    };
    let mut out = Cursor::new(Vec::new());
    everything::write(&mut out, parts, &info).ok()?;
    Some(out.into_inner())
}

/// The Export everything file's name for a day (`2026-12-14`).
pub fn file_name(day: &str) -> String {
    everything::file_name(KIND, day)
}

/// A file opened to bring in.
#[derive(Debug, Clone, Default)]
pub struct Opened {
    /// The parts it holds, as tick boxes (Clock's own parts for its data).
    pub parts: Vec<String>,
    /// Clock's own data file.
    pub data: Option<Map<String, Value>>,
    /// Each settings file's settings, plain.
    pub settings: BTreeMap<String, Map<String, Value>>,
    /// The Plenty Connect details.
    pub connect: Option<Value>,
}

/// Whether these bytes are a locked file (`.locked`): it needs its password first.
pub fn is_locked(bytes: &[u8]) -> bool {
    plenty_crypto::locked::is_locked(bytes)
}

/// Opens a file: an Export everything file, or Clock's own `.json`. Err with plain words when it's neither.
pub fn open(bytes: &[u8]) -> Result<Opened, String> {
    if bytes.len() > clock::data::MAX_IMPORT_BYTES {
        return Err(clock::data::ImportError::TooBig.words());
    }
    let mut data = Vec::new();
    match everything::open(Cursor::new(bytes), &mut data) {
        Ok(Some(o)) => {
            let mut out = Opened::default();
            if o.data_name.is_some() {
                if let Ok(d) = clock::data::parse_file(&data) {
                    let listed = o.parts();
                    let mut kinds: Vec<String> = DATA_PARTS
                        .iter()
                        .filter(|p| listed.iter().any(|x| x == p.0))
                        .map(|p| p.0.to_string())
                        .collect();
                    if kinds.is_empty() {
                        // 0.20.4's file: whichever kinds it holds
                        let held: Vec<Kind> = d
                            .get("items")
                            .and_then(Value::as_array)
                            .map(|a| {
                                a.iter()
                                    .filter_map(|i| {
                                        i.get("kind").and_then(Value::as_str).and_then(Kind::parse)
                                    })
                                    .collect()
                            })
                            .unwrap_or_default();
                        kinds = DATA_PARTS
                            .iter()
                            .filter(|p| p.2.iter().any(|k| held.contains(k)))
                            .map(|p| p.0.to_string())
                            .collect();
                    }
                    out.parts.extend(kinds);
                    out.data = Some(d);
                }
            }
            if let Some(s) = o
                .files
                .get("settings.json")
                .and_then(|b| serde_json::from_slice::<Value>(b).ok())
                .and_then(|v| v.as_object().cloned())
            {
                for (file, m) in s {
                    if let Value::Object(m) = m {
                        out.settings.insert(
                            file,
                            m.iter().map(|(k, v)| (k.clone(), untyped(v))).collect(),
                        );
                    }
                }
                out.parts.push(everything::SETTINGS.into());
            } else if out
                .data
                .as_ref()
                .is_some_and(|d| d.contains_key("settings"))
            {
                out.parts.push(everything::SETTINGS.into());
            }
            if let Some(c) = o
                .files
                .get("connect.json")
                .and_then(|b| serde_json::from_slice::<Value>(b).ok())
            {
                out.connect = Some(c);
                out.parts.push(everything::CONNECT.into());
            }
            if out.parts.is_empty() {
                return Err(crate::w("plenty_everything_nothing"));
            }
            Ok(out)
        }
        Ok(None) | Err(_) => {
            let d = clock::data::parse_file(bytes).map_err(|e| e.words())?;
            let mut out = Opened {
                parts: DATA_PARTS.iter().map(|p| p.0.to_string()).collect(),
                ..Opened::default()
            };
            if d.contains_key("settings") {
                out.parts.push(everything::SETTINGS.into());
            }
            out.data = Some(d);
            Ok(out)
        }
    }
}

/// What bringing in the parts ticked gives.
#[derive(Debug, Clone, Default)]
pub struct Brought {
    /// New records to keep (checked, not yet sent).
    pub added: Vec<Record>,
    /// Clock's settings to apply ([`Settings::apply`]).
    pub clock_settings: Option<Map<String, Value>>,
    /// The shared settings to take (plain).
    pub prefs: Option<Map<String, Value>>,
    /// The Plenty Connect details, when ticked: what to say and the interval.
    pub connect: Option<plenty_backup::everything::ConnectAfter>,
    /// What's to go back in the recycle bin (never live), with when each was deleted ([`crate::keep::Clock::put_in_bin`]).
    pub binned: Vec<Binned>,
    /// What happened, in words.
    pub said: Vec<String>,
}

/// The file's bin: each thing of the kinds ticked that isn't here already (`existing`, `added`: the same id, or the
/// same thing) and hasn't waited 30 days.
fn binned_in(
    d: &Map<String, Value>,
    existing: &[Record],
    added: &[Record],
    kinds: &[Kind],
    now: i64,
) -> Vec<Binned> {
    let mut out: Vec<Binned> = Vec::new();
    for e in d.get("bin").and_then(Value::as_array).into_iter().flatten() {
        let at = e.get("at").and_then(Value::as_i64);
        let record = e.get("item").and_then(|i| Record::from_json(i, now));
        let (Some(at), Some(record)) = (at, record) else {
            continue;
        };
        let kind = record.kind();
        if !kinds.contains(&kind) || kind == Kind::Settings || now - at >= 30 * 86_400_000 {
            continue;
        }
        let here = existing
            .iter()
            .chain(added)
            .chain(out.iter().map(|b| &b.record))
            .any(|o| {
                o.id == record.id
                    || (!o.deleted && clock::record::same_thing(&o.item, &record.item))
            });
        if !here {
            out.push(Binned { record, at });
        }
    }
    out
}

/// Brings in the parts ticked from an opened file (`existing`: what's here, so nothing is doubled; with what's in
/// the bin, so nothing binned comes back live). The file's bin goes back to the bin ([`Brought::binned`]).
pub fn bring_in(
    o: &Opened,
    ticked: &[String],
    existing: &[Record],
    now: i64,
    joined_here: bool,
) -> Brought {
    let mut b = Brought::default();
    let kinds = kinds_of(ticked);
    if let Some(d) = &o.data {
        if !kinds.is_empty() {
            b.added = clock::data::new_items(d, existing, now)
                .into_iter()
                .filter(|r| kinds.contains(&r.kind()))
                .collect();
            b.binned = binned_in(d, existing, &b.added, &kinds, now);
            b.said
                .push(crate::fill("clk_imported", &[&b.added.len().to_string()]));
        }
    }
    if ticked.iter().any(|p| p == everything::SETTINGS) {
        let mut n = 0;
        let from_file = o.settings.get(SETTINGS_FILE).cloned().or_else(|| {
            o.data
                .as_ref()
                .and_then(|d| d.get("settings"))
                .and_then(Value::as_object)
                .cloned()
        });
        if let Some(c) = from_file {
            n += c.len();
            b.clock_settings = Some(c);
        }
        if let Some(p) = o.settings.get(PREFS) {
            n += p.len();
            b.prefs = Some(p.clone());
        }
        if n > 0 {
            b.said
                .push(crate::w("plenty_everything_did_settings").replace("%1$d", &n.to_string()));
        }
    }
    if ticked.iter().any(|p| p == everything::CONNECT) {
        if let Some(c) = &o.connect {
            let interval = c
                .get("interval")
                .and_then(Value::as_i64)
                .and_then(|m| i32::try_from(m).ok())
                .filter(|m| plenty_ui::settings::INTERVALS.contains(&i64::from(*m)));
            let joined = c.get("joined").and_then(Value::as_bool).unwrap_or(false);
            let say_rejoin = (joined && !joined_here).then(|| {
                c.get("house")
                    .and_then(Value::as_str)
                    .filter(|h| !h.trim().is_empty() && *h != "null")
                    .unwrap_or("Plenty Connect")
                    .chars()
                    .take(80)
                    .collect::<String>()
            });
            if let Some(h) = &say_rejoin {
                b.said
                    .push(crate::fill("plenty_everything_did_connect", &[h]));
            }
            b.connect = Some(plenty_backup::everything::ConnectAfter {
                interval,
                say_rejoin,
            });
        }
    }
    if b.said.is_empty() {
        b.said.push(crate::w("plenty_everything_nothing"));
    }
    b
}

/// What's stored, for its dialog: how many of each.
pub fn whats_stored(records: &[Record], bin: usize) -> String {
    let n = |k: Kind| {
        records
            .iter()
            .filter(|r| !r.deleted && r.kind() == k)
            .count() as i64
    };
    [
        crate::count("clk_stored_alarms", n(Kind::Alarm)),
        crate::count("clk_stored_groups", n(Kind::Group)),
        crate::count("clk_stored_timers", n(Kind::Timer)),
        crate::count("clk_stored_times", n(Kind::Laps)),
        crate::count("clk_stored_cities", n(Kind::City)),
        crate::count("clk_stored_bin", bin as i64),
    ]
    .join("\n")
}

/// The bin as a file (Export the bin): every thing in it as Clock's own file, so it can be brought in again.
pub fn bin_file(binned: &[Record], settings: &Settings) -> Vec<u8> {
    let live: Vec<Record> = binned
        .iter()
        .map(|r| Record {
            deleted: false,
            ..r.clone()
        })
        .collect();
    let mut v = clock::data::export_json(&live, settings);
    if let Some(o) = v.as_object_mut() {
        o.remove("settings");
    }
    serde_json::to_vec_pretty(&v).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::phone::Phone;
    use clock::record::{Alarm, City, Item, TimerPreset};

    fn records() -> Vec<Record> {
        let mut a = Alarm::new(0);
        a.hour = 6;
        vec![
            Record::new("a", Item::Alarm(a)),
            Record::new("t", Item::Timer(TimerPreset::new(60, "Tea", 0))),
            Record::new(
                "c",
                Item::City(City {
                    zone: "Europe/London".into(),
                    name: "London".into(),
                    order: 0,
                    extra: Map::new(),
                }),
            ),
        ]
    }

    fn from<'a>(r: &'a [Record], s: &'a Settings, p: &'a Map<String, Value>) -> ExportFrom<'a> {
        ExportFrom {
            records: r,
            settings: s,
            prefs: p,
            connect: Some(json!({"joined": true, "house": "Home", "interval": 60})),
            local: jiff::civil::date(2026, 12, 14).at(9, 30, 0, 0),
            now: 5,
            version: "0.21.0",
            bin: Vec::new(),
        }
    }

    #[test]
    fn only_the_parts_ticked_go_and_come_back() {
        let r = records();
        let mut s = Settings::new();
        s.set("snooze", &json!(7)).unwrap();
        s.set("alarm_sound", &json!("content://x")).unwrap();
        let mut prefs = Map::new();
        prefs.insert("plenty_theme_mode".into(), json!(2));
        let ticked = vec!["data:alarms".to_string(), "settings".to_string()];
        let file = export(&from(&r, &s, &prefs), &ticked).unwrap();
        let o = open(&file).unwrap();
        assert_eq!(o.parts, vec!["data:alarms", "settings"]);
        let b = bring_in(&o, &o.parts, &[], 9, false);
        assert_eq!(b.added.len(), 1);
        assert_eq!(b.added[0].id, "a");
        let cs = b.clock_settings.unwrap();
        assert_eq!(cs.get("snooze"), Some(&json!(7)));
        // this phone's own never go in a file
        assert!(!cs.contains_key("alarm_sound"));
        assert_eq!(b.prefs.unwrap().get("plenty_theme_mode"), Some(&json!(2)));
        // already here: nothing doubled
        let again = bring_in(&o, &o.parts, &r, 9, false);
        assert!(again.added.is_empty());
    }

    #[test]
    fn connect_details_and_everything() {
        let r = records();
        let s = Settings::new();
        let p = Map::new();
        let file = export(&from(&r, &s, &p), &parts()).unwrap();
        let o = open(&file).unwrap();
        assert_eq!(o.parts, parts());
        let b = bring_in(&o, &parts(), &[], 9, false);
        assert_eq!(b.added.len(), 3);
        let c = b.connect.unwrap();
        assert_eq!(c.interval, Some(60));
        assert_eq!(c.say_rejoin.as_deref(), Some("Home"));
        // the file says `data` for 0.20.4
        let mut sink = Vec::new();
        let opened = everything::open(Cursor::new(file), &mut sink)
            .unwrap()
            .unwrap();
        assert!(opened.parts().contains(&"data".to_string()));
    }

    #[test]
    fn files_from_0_20_4() {
        // a lone Clock file
        let text = r#"{"app":"clock","v":1,"items":[{"kind":"city","zone":"Asia/Tokyo","name":"Tokyo","order":0,"id":"x"}],"settings":{"snooze":3}}"#;
        let o = open(text.as_bytes()).unwrap();
        let b = bring_in(&o, &o.parts, &[], 1, false);
        assert_eq!(b.added.len(), 1);
        assert_eq!(b.clock_settings.unwrap().get("snooze"), Some(&json!(3)));
        // 0.20.4's Export everything: `data` only, typed settings
        let data = text.as_bytes().to_vec();
        let settings = br#"{"plenty_clock":{"snooze":{"t":"i","v":4}},"Prefs":{"plenty_bold":{"t":"b","v":true}}}"#.to_vec();
        let parts = vec![
            Part::new("data", &["data"], move || {
                Ok(Entry::bytes("data/plenty-clock-2026-12-01-0900.json", data))
            }),
            Part::new("settings", &["settings"], move || {
                Ok(Entry::bytes("settings.json", settings))
            }),
        ];
        let info = Info {
            app: APP.into(),
            app_name: "Plenty Clock".into(),
            version: Some("0.20.4".into()),
            made: 1,
        };
        let mut out = Cursor::new(Vec::new());
        everything::write(&mut out, parts, &info).unwrap();
        let o = open(&out.into_inner()).unwrap();
        assert_eq!(o.parts, vec!["data:cities", "settings"]);
        let b = bring_in(&o, &o.parts, &[], 1, false);
        assert_eq!(b.added.len(), 1);
        assert_eq!(b.clock_settings.unwrap().get("snooze"), Some(&json!(4)));
        assert_eq!(b.prefs.unwrap().get("plenty_bold"), Some(&json!(true)));
        assert!(open(b"rubbish").is_err());
    }

    #[test]
    fn the_bin_goes_in_the_backup_and_comes_back_to_the_bin() {
        let phone = crate::fake::Fake::new();
        let dir = tempfile::tempdir().unwrap();
        let mut c = crate::keep::Clock::open(&phone, Some(dir.path()));
        let mut a = Alarm::new(phone.now());
        a.hour = 6;
        c.put_alarm(&phone, "a1", a);
        let t = TimerPreset::new(61, "Binned tea", 0);
        c.put_item(&phone, "t1", Item::Timer(t));
        c.delete(&phone, "t1", true);
        let at = c.bin(&phone)[0].at;
        let (s, p) = (Settings::new(), Map::new());
        let mut f = from(&c.records, &s, &p);
        f.bin = c.bin(&phone);
        let file = export(&f, &parts()).unwrap();
        let dir2 = tempfile::tempdir().unwrap();
        let mut fresh = crate::keep::Clock::open(&phone, Some(dir2.path()));
        let o = open(&file).unwrap();
        let bring = |fresh: &crate::keep::Clock| {
            let mut here = fresh.records.clone();
            here.extend(fresh.bin(&phone).into_iter().map(|b| b.record));
            bring_in(&o, &parts(), &here, phone.now(), false)
        };
        let b = bring(&fresh);
        for r in &b.added {
            fresh.put_item(&phone, &r.id, r.item.clone());
        }
        assert_eq!(fresh.put_in_bin(&phone, &b.binned), 1);
        assert!(fresh.alarm("a1").is_some(), "the live one is live");
        assert!(fresh.records.iter().all(|r| r.id != "t1"), "not live");
        let bin = fresh.bin(&phone);
        assert_eq!(bin.len(), 1, "back in the bin");
        assert_eq!((bin[0].record.id.as_str(), bin[0].at), ("t1", at));
        // again: nothing more
        let b = bring(&fresh);
        assert!(b.added.is_empty() && b.binned.is_empty());
    }

    #[test]
    fn stored_and_the_bin() {
        let r = records();
        let said = whats_stored(&r, 2);
        assert!(said.contains("1 alarm"));
        let f = bin_file(&r, &Settings::new());
        let back = clock::data::import(&f, &[], 1).unwrap();
        assert_eq!(back.added.len(), 3);
    }
}
