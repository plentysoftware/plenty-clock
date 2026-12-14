//! Sync with another device and Sync through a folder for Clock (0.20.4's `ClockPhoneSync`), through Plenty Core's
//! runner (`plenty_sync::phone::runner`): your alarms, groups, saved timers, world clocks, saved times and Clock's
//! settings, kept the same on your own phones without a server. The records are the ones Plenty Connect gets
//! (collection `alarms`); the last change wins, and something deleted on the other phone goes to the recycle bin here.
//!
//! - Ids: a thing keeps one id everywhere, so that id is the one other phones know it by too: something that also
//!   came through Plenty Connect stays one thing.
//! - Settings: one record, `settings`, the same on both phones (phone-only settings and secrets never go). Plenty
//!   Connect's per-phone settings records aren't sent this way.
//! - The four "What this app sends" switches are honoured both ways (new in 0.21.0): a kind that's off is neither
//!   sent nor taken, and never deleted on the other phone.

use plenty_store::Store;
use plenty_sync::phone::core::{Records, Store as SyncStore};
use serde_json::{json, Map, Value};

use clock::record::{Kind, Record};
use clock::sync::Sends;

use crate::keep::COLLECTION;

/// The settings record's id (0.20.4's).
pub const SETTINGS: &str = "settings";
/// The app's key, as other phones know it.
pub const APP: &str = "clock";
/// The background job that syncs with your other phones and the folder.
pub const JOB: &str = "other_sync";
/// The short job a few seconds after a change.
pub const JOB_SOON: &str = "other_sync_soon";

/// Clock's records for the runner.
pub struct ClockRecords<'a> {
    /// Clock's store.
    pub store: &'a Store,
    /// The four switches.
    pub sends: Sends,
    /// Clock's settings now (`Settings::snapshot`: never phone-only ones or secrets).
    pub settings: &'a (dyn Fn() -> Map<String, Value> + Sync),
    /// Uses settings that came from another phone.
    pub apply: &'a (dyn Fn(&Map<String, Value>) + Sync),
    /// Now (ms).
    pub now: &'a (dyn Fn() -> i64 + Sync),
}

impl ClockRecords<'_> {
    fn kind_of(data: &Map<String, Value>) -> Option<Kind> {
        data.get("kind")
            .and_then(Value::as_str)
            .and_then(Kind::parse)
    }
}

impl SyncStore for ClockRecords<'_> {
    fn records(&self, collection: &str) -> Result<Records, String> {
        if collection != COLLECTION {
            return Ok(Vec::new());
        }
        let now = (self.now)();
        let mut out: Records = self
            .store
            .list(COLLECTION)
            .map_err(|_| "Clock's things couldn't be read.".to_string())?
            .into_iter()
            .filter(|s| !s.deleted)
            .filter_map(|s| {
                let r = Record::from_json_with_id(&s.data, &s.id, now)?;
                if r.kind() == Kind::Settings {
                    return None;
                }
                Some((s.id, s.data.as_object()?.clone()))
            })
            .collect();
        let mut settings = Map::new();
        settings.insert("kind".into(), json!("settings"));
        settings.insert("values".into(), Value::Object((self.settings)()));
        out.push((SETTINGS.to_string(), settings));
        Ok(out)
    }

    fn include(&self, _collection: &str, _local: &str, data: &Map<String, Value>) -> bool {
        Self::kind_of(data).is_some_and(|k| self.sends.allows(k))
    }

    fn shared_id_of(&self, _c: &str, local: &str, _data: &Map<String, Value>) -> Option<String> {
        Some(local.to_string())
    }

    fn write(
        &self,
        collection: &str,
        local: Option<&str>,
        data: &Map<String, Value>,
    ) -> Result<Option<String>, String> {
        if collection != COLLECTION {
            return Ok(None);
        }
        let Some(kind) = Self::kind_of(data) else {
            return Ok(None);
        };
        // a kind that's turned off here isn't taken
        if !self.sends.allows(kind) {
            return Ok(None);
        }
        if kind == Kind::Settings {
            if let Some(v) = data.get("values").and_then(Value::as_object) {
                (self.apply)(v);
            }
            return Ok(Some(SETTINGS.to_string()));
        }
        let id = local
            .map(str::to_string)
            .unwrap_or_else(|| crate::keep::new_id(None));
        let now = (self.now)();
        let value = Value::Object(data.clone());
        if Record::from_json_with_id(&value, &id, now).is_none() {
            return Ok(None);
        }
        self.store
            .put(COLLECTION, &id, value, now)
            .map_err(|_| "Clock's things couldn't be saved.".to_string())?;
        Ok(Some(id))
    }

    fn delete(&self, collection: &str, local: &str) -> Result<(), String> {
        if collection != COLLECTION || local == SETTINGS {
            return Ok(());
        }
        let here = self.store.get(COLLECTION, local).ok().flatten();
        if here.is_some_and(|s| !s.deleted) {
            self.store
                .delete(COLLECTION, local, (self.now)())
                .map_err(|_| "Clock's things couldn't be changed.".to_string())?;
        }
        Ok(())
    }
}

/// What Clock would give other phones now, as one short hash: a change here makes a short round worth trying.
pub fn fingerprint(records: &[Record], settings: &clock::settings::Settings) -> String {
    let mut m = Map::new();
    for r in records {
        m.insert(r.id.clone(), r.to_json(false));
    }
    m.insert(SETTINGS.into(), Value::Object(settings.snapshot()));
    plenty_sync::phone::ledger::hash_of(&m)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    fn store() -> (tempfile::TempDir, Store) {
        let d = tempfile::tempdir().unwrap();
        let s = Store::open(d.path()).unwrap();
        (d, s)
    }

    #[test]
    fn clocks_records_go_with_the_settings_and_honour_the_switches() {
        let (_d, s) = store();
        s.put(
            COLLECTION,
            "a1",
            json!({"kind": "alarm", "hour": 6, "minute": 30}),
            1,
        )
        .unwrap();
        s.put(
            COLLECTION,
            "c1",
            json!({"kind": "city", "zone": "Europe/Paris"}),
            1,
        )
        .unwrap();
        // Plenty Connect's per-phone settings record isn't sent this way
        s.put(
            COLLECTION,
            "s1",
            json!({"kind": "settings", "values": {}, "changed": 4}),
            1,
        )
        .unwrap();
        let applied = Mutex::new(None);
        let settings = || {
            let mut m = Map::new();
            m.insert("snooze".into(), json!(7));
            m
        };
        let apply = |m: &Map<String, Value>| *applied.lock().unwrap() = Some(m.clone());
        let now = || 100;
        let sends = Sends {
            cities: false,
            ..Sends::default()
        };
        let r = ClockRecords {
            store: &s,
            sends,
            settings: &settings,
            apply: &apply,
            now: &now,
        };
        let all = r.records(COLLECTION).unwrap();
        let ids: Vec<&str> = all.iter().map(|(i, _)| i.as_str()).collect();
        assert_eq!(ids, vec!["a1", "c1", "settings"]);
        assert_eq!(all[2].1["values"]["snooze"], 7);
        assert!(r.include(COLLECTION, "a1", &all[0].1));
        assert!(
            !r.include(COLLECTION, "c1", &all[1].1),
            "world clocks are off"
        );
        assert!(r.include(COLLECTION, "settings", &all[2].1));
        // a city from the other phone isn't taken; an alarm is; settings are used
        let city = json!({"kind": "city", "zone": "Asia/Tokyo"});
        assert_eq!(
            r.write(COLLECTION, None, city.as_object().unwrap())
                .unwrap(),
            None
        );
        let alarm = json!({"kind": "alarm", "hour": 7, "minute": 0});
        let id = r
            .write(COLLECTION, None, alarm.as_object().unwrap())
            .unwrap()
            .unwrap();
        assert_eq!(s.get(COLLECTION, &id).unwrap().unwrap().data["hour"], 7);
        let st = json!({"kind": "settings", "values": {"snooze": 9}});
        assert_eq!(
            r.write(COLLECTION, None, st.as_object().unwrap())
                .unwrap()
                .as_deref(),
            Some(SETTINGS)
        );
        assert_eq!(applied.lock().unwrap().as_ref().unwrap()["snooze"], 9);
        // a delete from the other phone goes to the bin here; the settings record is never deleted
        r.delete(COLLECTION, "a1").unwrap();
        assert!(s.get(COLLECTION, "a1").unwrap().unwrap().deleted);
        r.delete(COLLECTION, SETTINGS).unwrap();
        // nonsense isn't kept
        let junk = json!({"kind": "spaceship"});
        assert_eq!(
            r.write(COLLECTION, None, junk.as_object().unwrap())
                .unwrap(),
            None
        );
    }
}
