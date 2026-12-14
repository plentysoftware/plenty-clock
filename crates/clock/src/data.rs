//! Clock's own file, both ways (0.20.4's `ClockData`): `plenty-clock-YYYY-MM-DD-HHmm.json`, holding
//! `{"app":"clock","v":1,"items":[…],"settings":{…}}`. Files from 0.20.4 come in here, and files from here go into
//! 0.20.4: the same shape, the same fields in the same order.

use serde_json::{Map, Value};

use crate::record::{same_thing, Kind, Record};
use crate::settings::Settings;
use crate::words::{fill, w};

/// The biggest file looked at (far more than anyone's alarms).
pub const MAX_IMPORT_BYTES: usize = 16 * 1024 * 1024;

/// An export: its file name and what's in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Export {
    /// `plenty-clock-2026-12-14-0930.json`
    pub file_name: String,
    /// The JSON, laid out with two spaces as 0.20.4's.
    pub text: String,
}

/// The file name for an export made at `at` (the phone's local time).
pub fn file_name(at: jiff::civil::DateTime) -> String {
    format!(
        "plenty-clock-{:04}-{:02}-{:02}-{:02}{:02}.json",
        at.year(),
        at.month(),
        at.day(),
        at.hour(),
        at.minute()
    )
}

/// The file's JSON: every record not deleted (the settings records left out: the file carries the settings
/// themselves), without what Plenty Connect needs, then the settings ([`Settings::snapshot`]).
pub fn export_json(records: &[Record], settings: &Settings) -> Value {
    let items: Vec<Value> = records
        .iter()
        .filter(|r| !r.deleted && r.kind() != Kind::Settings)
        .map(|r| r.to_json(false))
        .collect();
    let mut o = Map::new();
    o.insert("app".into(), Value::from("clock"));
    o.insert("v".into(), Value::from(1));
    o.insert("items".into(), Value::Array(items));
    o.insert("settings".into(), Value::Object(settings.snapshot()));
    Value::Object(o)
}

/// An export made at `at`.
pub fn export(records: &[Record], settings: &Settings, at: jiff::civil::DateTime) -> Export {
    let v = export_json(records, settings);
    Export {
        file_name: file_name(at),
        text: serde_json::to_string_pretty(&v).unwrap_or_default(),
    }
}

/// Why a file couldn't be brought in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportError {
    /// Not JSON, or no `items`: "That isn't a Plenty Clock file."
    NotBackup,
    /// Far too big to be one.
    TooBig,
}

impl ImportError {
    /// In plain words.
    pub fn words(self) -> String {
        match self {
            ImportError::NotBackup => w("clk_not_backup"),
            ImportError::TooBig => w("clk_import_too_big"),
        }
    }
}

/// What bringing a file in found.
#[derive(Debug, Clone, PartialEq)]
pub struct Imported {
    /// The new records, each checked, not yet sent (rev 0, waiting to send).
    pub added: Vec<Record>,
    /// The file's settings, if it has them: give them to [`Settings::apply`].
    pub settings: Option<Map<String, Value>>,
}

impl Imported {
    /// "Added 12 alarms, timers and cities".
    pub fn words(&self) -> String {
        fill("clk_imported", &[&self.added.len().to_string()])
    }
}

/// Reads a file's text as JSON with `items`, or says why not.
pub fn parse_file(bytes: &[u8]) -> Result<Map<String, Value>, ImportError> {
    if bytes.len() > MAX_IMPORT_BYTES {
        return Err(ImportError::TooBig);
    }
    let v: Value = serde_json::from_slice(bytes).map_err(|_| ImportError::NotBackup)?;
    match v {
        Value::Object(o) if o.get("items").is_some_and(Value::is_array) => Ok(o),
        _ => Err(ImportError::NotBackup),
    }
}

/// The new things in a file's `items`, as 0.20.4's `importJson`: each checked as it's read; settings records,
/// deleted ones, and anything already here (the same id, or the same thing) are left out.
pub fn new_items(o: &Map<String, Value>, existing: &[Record], now_ms: i64) -> Vec<Record> {
    let mut added: Vec<Record> = Vec::new();
    let Some(items) = o.get("items").and_then(Value::as_array) else {
        return added;
    };
    for v in items {
        let Some(r) = Record::from_json(v, now_ms) else {
            continue;
        };
        if r.kind() == Kind::Settings || r.deleted {
            continue;
        }
        let here = existing.iter().chain(added.iter());
        let mut taken = false;
        for o in here {
            if o.id == r.id || (!o.deleted && same_thing(&o.item, &r.item)) {
                taken = true;
                break;
            }
        }
        if taken {
            continue;
        }
        added.push(Record {
            rev: 0,
            dirty: true,
            deleted: false,
            ..r
        });
    }
    added
}

/// Brings in a file (`existing`: what's here already).
pub fn import(bytes: &[u8], existing: &[Record], now_ms: i64) -> Result<Imported, ImportError> {
    let o = parse_file(bytes)?;
    Ok(Imported {
        added: new_items(&o, existing, now_ms),
        settings: o.get("settings").and_then(Value::as_object).cloned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::{Alarm, Item, TimerPreset};
    use serde_json::json;

    #[test]
    fn the_file_name() {
        let at = jiff::civil::date(2026, 12, 4).at(9, 5, 0, 0);
        assert_eq!(file_name(at), "plenty-clock-2026-12-04-0905.json");
    }

    #[test]
    fn refuses_what_isnt_a_clock_file() {
        for bad in [
            &b"not json"[..],
            b"[1,2]",
            b"{}",
            b"{\"items\": 3}",
            b"",
            b"\xff\xfe",
        ] {
            assert_eq!(import(bad, &[], 0), Err(ImportError::NotBackup));
        }
        let big = vec![b' '; MAX_IMPORT_BYTES + 1];
        assert_eq!(import(&big, &[], 0), Err(ImportError::TooBig));
        assert_eq!(
            ImportError::NotBackup.words(),
            "That isn't a Plenty Clock file."
        );
        assert_eq!(
            import(b"{\"items\": []}", &[], 0).map(|i| i.words()),
            Ok("Added 0 alarms, timers and cities".into())
        );
    }

    #[test]
    fn leaves_out_what_is_already_here() {
        let mut a = Alarm::new(0);
        a.hour = 6;
        let here = vec![
            Record::new("t1", Item::Timer(TimerPreset::new(60, "", 0))),
            Record::new("a1", Item::Alarm(a)),
        ];
        let file = json!({"items": [
            {"kind": "timer", "id": "other", "seconds": 60, "label": " "},
            {"kind": "timer", "id": "t1", "seconds": 90},
            {"kind": "alarm", "id": "a2", "hour": 6, "minute": 0, "on": false},
            {"kind": "alarm", "id": "a3", "hour": 7, "deleted": true},
            {"kind": "settings", "id": "s", "values": {}},
            {"kind": "timer", "id": "new1", "seconds": 120, "rev": 9, "dirty": false},
            {"kind": "timer", "id": "new2", "seconds": 120},
            {"kind": "rocket", "id": "r"},
            "nonsense"
        ], "settings": {"snooze": 5}});
        let got = import(file.to_string().as_bytes(), &here, 0);
        let Ok(got) = got else {
            panic!("not what was expected");
        };
        let ids: Vec<&str> = got.added.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, ["new1"]);
        assert_eq!(got.added.first().map(|r| (r.rev, r.dirty)), Some((0, true)));
        assert_eq!(got.words(), "Added 1 alarms, timers and cities");
        let mut s = Settings::new();
        s.apply(&got.settings.unwrap_or_default());
        assert_eq!(s.int("snooze"), 5);
    }

    #[test]
    fn export_leaves_out_deleted_and_settings_records() {
        let mut gone = Record::new("x", Item::Timer(TimerPreset::new(5, "", 0)));
        gone.deleted = true;
        let mut sent = Record::new("t", Item::Timer(TimerPreset::new(60, "", 0)));
        sent.rev = 4;
        let settings_rec = Record::new(
            "s",
            Item::Settings(crate::record::SettingsRecord {
                values: Map::new(),
                changed: 1,
                extra: Map::new(),
            }),
        );
        let mut s = Settings::new();
        s.set("snooze", &json!(5)).ok();
        s.set("alarm_sound", &json!("content://mine")).ok();
        let e = export(
            &[gone, sent, settings_rec],
            &s,
            jiff::civil::date(2026, 12, 14).at(9, 30, 0, 0),
        );
        assert_eq!(e.file_name, "plenty-clock-2026-12-14-0930.json");
        let v: Value = serde_json::from_str(&e.text).unwrap_or_default();
        assert_eq!(
            v,
            json!({"app": "clock", "v": 1, "items": [
                {"kind": "timer", "label": "", "seconds": 60, "order": 0, "repeat": false, "sound": "", "soundName": "", "id": "t"}
            ], "settings": {"snooze": 5}})
        );
    }
}
