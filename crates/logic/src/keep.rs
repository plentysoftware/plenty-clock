//! What Clock keeps, and where:
//!
//! - **Alarms and groups** (and the other kinds the engine knows, kept untouched) in Plenty Core's store, in the
//!   collection `alarms`, in the engine's record shapes (0.20.4's fields and order), ids unchanged.
//! - **Clock's settings** in device-protected storage (`plenty_clock.json`), as 0.20.4 kept `plenty_clock` there,
//!   so alarms ring with the right snooze and sound before the phone is first unlocked.
//! - **Clock's own small state** in device-protected storage (`clock-state.json`): snoozes, the missed-alarm note,
//!   one-offs that rang while locked, the groups that are off, the colours last seen.
//! - **The locked copy** (`alarms-locked.json`, device-protected): just the alarms, as 0.20.4 wrote it (a JSON list
//!   of each alarm's record with its `id`), rewritten after every change, read when the store can't be.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use clock::record::{data, Alarm, City, Group, Item, Kind, Record, SavedTime, TimerPreset};
use clock::settings::Settings;
use plenty_store::Store;
use serde_json::{json, Map, Value};

use crate::phone::Phone;

/// The collection in Plenty Core's store (0.20.4's Plenty Connect collection).
pub const COLLECTION: &str = clock::sync::COLLECTION;
/// The locked copy of the alarms, in device-protected storage.
pub const LOCKED_FILE: &str = "alarms-locked.json";
/// Clock's settings, in device-protected storage.
pub const SETTINGS_FILE: &str = "plenty_clock.json";
/// Clock's own small state, in device-protected storage.
pub const STATE_FILE: &str = "clock-state.json";
/// Days something stays in the recycle bin.
pub const BIN_DAYS: i64 = plenty_store::BIN_DAYS;
const DAY_MS: i64 = 86_400_000;

/// An alarm snoozed: when it rings again, and how many snoozes this ring has had.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Snooze {
    /// When the snooze rings (ms).
    pub until: i64,
    /// Snoozes done this ring.
    pub done: i64,
}

/// Clock's own small state, this phone's only (never synced or exported).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct State {
    /// Snoozed alarms, by alarm id.
    pub snoozes: BTreeMap<String, Snooze>,
    /// The missed-alarm note: the alarm's id and when it should have rung, until it's seen.
    pub missed: Option<(String, i64)>,
    /// One-off alarms that rang while the phone was locked: off in the real list once it can be read.
    pub rang_off: BTreeSet<String>,
    /// The ids of the groups that are off (so the locked copy rings as the real list would).
    pub off_groups: BTreeSet<String>,
    /// The ringing screen's colours, as last seen.
    pub bar: u32,
    /// Its accent.
    pub accent: u32,
    /// The permissions alarms need have been asked for (when the first alarm was saved).
    pub asked: bool,
    /// First open is done.
    pub first_done: bool,
    /// Times are shown on a 24-hour clock (Format, as last seen), for the ringing words.
    pub h24: bool,
    /// Temperatures in Fahrenheit (Format, as last seen), for the read-out's weather.
    pub fahrenheit: bool,
    /// The first saved timers (1, 5 and 10 min) were made.
    pub presets_made: bool,
    /// "Are you awake?" to ask, by alarm id: when.
    pub awake: BTreeMap<String, i64>,
    /// How many times "Are you awake?" has asked after this alarm's last ring.
    pub awake_count: BTreeMap<String, i64>,
    /// "Are you awake?" asked: when the alarm rings again with no answer, by alarm id.
    pub awake_again: BTreeMap<String, i64>,
}

impl Default for State {
    fn default() -> Self {
        State {
            snoozes: BTreeMap::new(),
            missed: None,
            rang_off: BTreeSet::new(),
            off_groups: BTreeSet::new(),
            bar: crate::BAR,
            accent: crate::ACCENT,
            asked: false,
            first_done: false,
            h24: false,
            fahrenheit: false,
            presets_made: false,
            awake: BTreeMap::new(),
            awake_count: BTreeMap::new(),
            awake_again: BTreeMap::new(),
        }
    }
}

impl State {
    /// From its file (anything odd becomes the default).
    pub fn from_json(text: &str) -> State {
        let v: Value = serde_json::from_str(text).unwrap_or(Value::Null);
        let mut s = State::default();
        let Some(o) = v.as_object() else {
            return s;
        };
        if let Some(sn) = o.get("snoozes").and_then(Value::as_object) {
            for (id, x) in sn {
                let until = x.get("until").and_then(Value::as_i64).unwrap_or(0);
                let done = x
                    .get("done")
                    .and_then(Value::as_i64)
                    .unwrap_or(0)
                    .clamp(0, 1000);
                if until > 0 {
                    s.snoozes.insert(id.clone(), Snooze { until, done });
                }
            }
        }
        if let Some(m) = o.get("missed").and_then(Value::as_object) {
            let id = m.get("id").and_then(Value::as_str).unwrap_or("");
            let at = m.get("at").and_then(Value::as_i64).unwrap_or(0);
            if !id.is_empty() && at > 0 {
                s.missed = Some((id.to_string(), at));
            }
        }
        let set = |k: &str| -> BTreeSet<String> {
            o.get(k)
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default()
        };
        s.rang_off = set("rang_off");
        s.off_groups = set("off_groups");
        let colour = |k: &str, d: u32| {
            o.get(k)
                .and_then(Value::as_u64)
                .and_then(|c| u32::try_from(c & 0xFF_FF_FF).ok())
                .unwrap_or(d)
        };
        s.bar = colour("bar", crate::BAR);
        s.accent = colour("accent", crate::ACCENT);
        s.asked = o.get("asked").and_then(Value::as_bool).unwrap_or(false);
        s.first_done = o
            .get("first_done")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        s.h24 = o.get("h24").and_then(Value::as_bool).unwrap_or(false);
        s.fahrenheit = o
            .get("fahrenheit")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        s.presets_made = o
            .get("presets_made")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let times = |k: &str| -> BTreeMap<String, i64> {
            o.get(k)
                .and_then(Value::as_object)
                .map(|m| {
                    m.iter()
                        .filter_map(|(id, x)| Some((id.clone(), x.as_i64().filter(|a| *a > 0)?)))
                        .collect()
                })
                .unwrap_or_default()
        };
        s.awake = times("awake");
        s.awake_count = times("awake_count");
        s.awake_again = times("awake_again");
        s
    }

    /// As its file.
    pub fn to_json(&self) -> String {
        let snoozes: Map<String, Value> = self
            .snoozes
            .iter()
            .map(|(id, s)| (id.clone(), json!({"until": s.until, "done": s.done})))
            .collect();
        let mut o = json!({
            "snoozes": snoozes,
            "rang_off": self.rang_off.iter().collect::<Vec<_>>(),
            "off_groups": self.off_groups.iter().collect::<Vec<_>>(),
            "bar": self.bar,
            "accent": self.accent,
            "asked": self.asked,
            "first_done": self.first_done,
            "h24": self.h24,
            "fahrenheit": self.fahrenheit,
            "presets_made": self.presets_made,
            "awake": self.awake,
            "awake_count": self.awake_count,
            "awake_again": self.awake_again,
        });
        if let (Some((id, at)), Some(obj)) = (&self.missed, o.as_object_mut()) {
            obj.insert("missed".into(), json!({"id": id, "at": at}));
        }
        o.to_string()
    }
}

/// Clock's settings from device-protected storage.
pub fn load_settings(phone: &dyn Phone) -> Settings {
    let text = phone
        .device_read(SETTINGS_FILE)
        .and_then(|b| String::from_utf8(b).ok())
        .unwrap_or_default();
    match serde_json::from_str::<Value>(&text) {
        Ok(Value::Object(o)) => Settings::from_map(&o),
        _ => Settings::new(),
    }
}

/// Keeps Clock's settings in device-protected storage.
pub fn save_settings(phone: &dyn Phone, s: &Settings) {
    let text = Value::Object(s.values().clone()).to_string();
    if phone.device_write(SETTINGS_FILE, text.as_bytes()).is_err() {
        phone.log("settings: not written");
    }
}

/// Clock's own state from device-protected storage.
pub fn load_state(phone: &dyn Phone) -> State {
    phone
        .device_read(STATE_FILE)
        .and_then(|b| String::from_utf8(b).ok())
        .map(|t| State::from_json(&t))
        .unwrap_or_default()
}

/// Keeps Clock's own state.
pub fn save_state(phone: &dyn Phone, s: &State) {
    if phone
        .device_write(STATE_FILE, s.to_json().as_bytes())
        .is_err()
    {
        phone.log("state: not written");
    }
}

/// The locked copy as 0.20.4 wrote it: a JSON list of each alarm's record with its id.
pub fn locked_copy(records: &[Record]) -> String {
    Value::Array(
        records
            .iter()
            .filter(|r| r.kind() == Kind::Alarm && !r.deleted)
            .map(|r| r.to_json(false))
            .collect(),
    )
    .to_string()
}

/// The alarms in the locked copy.
pub fn read_locked(phone: &dyn Phone) -> Vec<Record> {
    let now = phone.now();
    let text = phone
        .device_read(LOCKED_FILE)
        .and_then(|b| String::from_utf8(b).ok())
        .unwrap_or_default();
    match serde_json::from_str::<Value>(&text) {
        Ok(Value::Array(a)) => a
            .iter()
            .filter_map(|v| Record::from_json(v, now))
            .filter(|r| r.kind() == Kind::Alarm)
            .collect(),
        _ => Vec::new(),
    }
}

/// A new id: the device prefix (once the phone is on a Plenty Connect server) and a random UUID, as 0.20.4 made
/// them (a plain UUID until then; the sync puts the prefix in front when it first sends it, as 0.20.4's did).
pub fn new_id(prefix: Option<&str>) -> String {
    let b = plenty_crypto::keys::random_bytes(16);
    let mut x = [0u8; 16];
    for (i, v) in b.iter().take(16).enumerate() {
        if let Some(slot) = x.get_mut(i) {
            *slot = *v;
        }
    }
    x[6] = (x[6] & 0x0F) | 0x40;
    x[8] = (x[8] & 0x3F) | 0x80;
    let hex: String = x.iter().map(|b| format!("{b:02x}")).collect();
    let uuid = format!(
        "{}-{}-{}-{}-{}",
        hex.get(0..8).unwrap_or(""),
        hex.get(8..12).unwrap_or(""),
        hex.get(12..16).unwrap_or(""),
        hex.get(16..20).unwrap_or(""),
        hex.get(20..32).unwrap_or("")
    );
    format!("{}{uuid}", prefix.unwrap_or(""))
}

/// Something in the recycle bin.
#[derive(Debug, Clone, PartialEq)]
pub struct Binned {
    /// The record.
    pub record: Record,
    /// When it was deleted (ms).
    pub at: i64,
}

/// Everything Clock keeps, opened.
pub struct Clock {
    /// Every record in the collection (not in the bin): alarms, groups, and the kinds later phases use, kept as
    /// they are.
    pub records: Vec<Record>,
    /// Clock's settings.
    pub settings: Settings,
    /// Clock's own state.
    pub state: State,
    /// The device prefix for new ids, once joined to Plenty Connect.
    pub prefix: Option<String>,
    store: Option<std::sync::Arc<Store>>,
    /// What the takeover of 0.20.4's data found, when this open did it.
    pub taken: Option<crate::takeover::Taken>,
}

impl Clock {
    /// Opens what's kept: the store in `dir` when it can be read (the phone has been unlocked), else only the
    /// locked copy. One-offs that rang while locked are turned off in the store once it's open.
    pub fn open(phone: &dyn Phone, dir: Option<&Path>) -> Clock {
        let store = if phone.unlocked() {
            dir.and_then(|d| Store::open(d).ok())
                .map(std::sync::Arc::new)
        } else {
            None
        };
        // the first open after the update from 0.20.4: its data comes across before anything is read or planned
        let taken = match (&store, dir) {
            (Some(s), Some(d)) => crate::takeover::run(phone, s, d),
            _ => None,
        };
        let mut c = Clock {
            records: Vec::new(),
            settings: load_settings(phone),
            state: load_state(phone),
            prefix: None,
            store,
            taken,
        };
        c.reload(phone);
        // new ids start with this phone's device prefix once it's joined (0.20.4 did the same)
        c.prefix = c.store.as_ref().and_then(|s| {
            plenty_model::source::Ledger::get(s.as_ref(), "connect.device")
                .ok()
                .flatten()
                .map(|d| format!("{}.", d.chars().take(12).collect::<String>()))
        });
        if c.store.is_some() && !c.state.rang_off.is_empty() {
            let off = std::mem::take(&mut c.state.rang_off);
            for id in off {
                if let Some(mut a) = c.alarm(&id).cloned() {
                    if a.days.is_empty() && a.on {
                        a.on = false;
                        a.skip_until = 0;
                        c.put_alarm(phone, &id, a);
                    }
                }
            }
            save_state(phone, &c.state);
        }
        c
    }

    /// A Clock with no store and nothing in it (a computer without files).
    pub fn empty(phone: &dyn Phone) -> Clock {
        Clock {
            records: Vec::new(),
            settings: load_settings(phone),
            state: load_state(phone),
            prefix: None,
            store: None,
            taken: None,
        }
    }

    /// The store, for the sync's background work (`None` before the first unlock).
    pub fn store(&self) -> Option<std::sync::Arc<Store>> {
        self.store.clone()
    }

    /// Whether the store is open (else only the locked copy is).
    pub fn has_store(&self) -> bool {
        self.store.is_some()
    }

    /// Reads the records again (the alarm hook may have changed them while the app was open).
    pub fn reload(&mut self, phone: &dyn Phone) {
        let now = phone.now();
        match &self.store {
            Some(s) => {
                self.records = s
                    .list(COLLECTION)
                    .unwrap_or_default()
                    .into_iter()
                    .filter_map(|st| {
                        let mut r = Record::from_json_with_id(&st.data, &st.id, now)?;
                        r.rev = st.rev;
                        Some(r)
                    })
                    .collect();
            }
            None => {
                let mut list = read_locked(phone);
                for r in &mut list {
                    if let Item::Alarm(a) = &mut r.item {
                        if self.state.rang_off.contains(&r.id) && a.days.is_empty() {
                            a.on = false;
                        }
                    }
                }
                self.records = list;
            }
        }
        self.settings = load_settings(phone);
        self.state = load_state(phone);
    }

    /// The alarms, in the order kept.
    pub fn alarms(&self) -> Vec<(&str, &Alarm)> {
        self.records
            .iter()
            .filter_map(|r| match &r.item {
                Item::Alarm(a) if !r.deleted => Some((r.id.as_str(), a)),
                _ => None,
            })
            .collect()
    }

    /// One alarm.
    pub fn alarm(&self, id: &str) -> Option<&Alarm> {
        self.records.iter().find_map(|r| match &r.item {
            Item::Alarm(a) if r.id == id && !r.deleted => Some(a),
            _ => None,
        })
    }

    /// The groups, by their order then name.
    pub fn groups(&self) -> Vec<(&str, &Group)> {
        let mut g: Vec<(&str, &Group)> = self
            .records
            .iter()
            .filter_map(|r| match &r.item {
                Item::Group(g) if !r.deleted => Some((r.id.as_str(), g)),
                _ => None,
            })
            .collect();
        g.sort_by(|a, b| a.1.order.cmp(&b.1.order).then(a.1.name.cmp(&b.1.name)));
        g
    }

    /// One group.
    pub fn group(&self, id: &str) -> Option<&Group> {
        self.records.iter().find_map(|r| match &r.item {
            Item::Group(g) if r.id == id && !r.deleted => Some(g),
            _ => None,
        })
    }

    /// The ids of the groups that are off.
    pub fn off_groups(&self) -> BTreeSet<String> {
        self.groups()
            .into_iter()
            .filter(|(_, g)| !g.on)
            .map(|(id, _)| id.to_string())
            .collect()
    }

    fn put(&mut self, phone: &dyn Phone, id: &str, item: Item) {
        let now = phone.now();
        if let Some(s) = &self.store {
            if s.put(COLLECTION, id, Value::Object(data(&item)), now)
                .is_err()
            {
                phone.log("store: a record wasn't written");
            }
        } else if let Item::Alarm(a) = &item {
            // locked: only a one-off turning off is remembered, for the real list after unlock
            if !a.on && a.days.is_empty() {
                self.state.rang_off.insert(id.to_string());
            }
        }
        match self.records.iter_mut().find(|r| r.id == id) {
            Some(r) => {
                r.item = item;
                r.dirty = true;
                r.deleted = false;
            }
            None => self.records.push(Record::new(id, item)),
        }
    }

    /// Keeps any record (a saved timer, a city, a saved time).
    pub fn put_item(&mut self, phone: &dyn Phone, id: &str, item: Item) {
        self.put(phone, id, item);
    }

    /// The saved timers, in their order.
    pub fn presets(&self) -> Vec<(&str, &TimerPreset)> {
        let mut v: Vec<(&str, &TimerPreset)> = self
            .records
            .iter()
            .filter_map(|r| match &r.item {
                Item::Timer(t) if !r.deleted => Some((r.id.as_str(), t)),
                _ => None,
            })
            .collect();
        v.sort_by(|a, b| a.1.order.cmp(&b.1.order).then(a.0.cmp(b.0)));
        v
    }

    /// The world clocks, in their order.
    pub fn cities(&self) -> Vec<(&str, &City)> {
        let mut v: Vec<(&str, &City)> = self
            .records
            .iter()
            .filter_map(|r| match &r.item {
                Item::City(c) if !r.deleted => Some((r.id.as_str(), c)),
                _ => None,
            })
            .collect();
        v.sort_by(|a, b| a.1.order.cmp(&b.1.order).then(a.0.cmp(b.0)));
        v
    }

    /// The saved stopwatch times, newest first.
    pub fn saved_times(&self) -> Vec<(&str, &SavedTime)> {
        let mut v: Vec<(&str, &SavedTime)> = self
            .records
            .iter()
            .filter_map(|r| match &r.item {
                Item::Laps(t) if !r.deleted => Some((r.id.as_str(), t)),
                _ => None,
            })
            .collect();
        v.sort_by(|a, b| b.1.at.cmp(&a.1.at).then(a.0.cmp(b.0)));
        v
    }

    /// Keeps an alarm (new or changed). Plan the rings after (see [`crate::plan::replan`]).
    pub fn put_alarm(&mut self, phone: &dyn Phone, id: &str, a: Alarm) {
        self.put(phone, id, Item::Alarm(a));
    }

    /// Keeps a group.
    pub fn put_group(&mut self, phone: &dyn Phone, id: &str, g: Group) {
        self.put(phone, id, Item::Group(g));
    }

    /// Deletes a record: to the recycle bin for 30 days with `bin`, otherwise past its 30 days at once (it never
    /// shows in the bin, and the store keeps only the note that it's gone, for Plenty Connect).
    pub fn delete(&mut self, phone: &dyn Phone, id: &str, bin: bool) {
        let now = phone.now();
        if let Some(s) = &self.store {
            let at = if bin {
                now
            } else {
                now - BIN_DAYS * DAY_MS - 1
            };
            if s.delete(COLLECTION, id, at).is_err() {
                phone.log("store: a record wasn't deleted");
            }
        }
        self.records.retain(|r| r.id != id);
        self.state.snoozes.remove(id);
    }

    /// Brings a record back from the recycle bin.
    pub fn put_back(&mut self, phone: &dyn Phone, id: &str) {
        if let Some(s) = &self.store {
            if s.put_back(COLLECTION, id).is_err() {
                phone.log("store: a record wasn't put back");
            }
        }
        self.reload(phone);
    }

    /// What's in the recycle bin (Clock's things deleted in the last 30 days), newest first.
    pub fn bin(&self, phone: &dyn Phone) -> Vec<Binned> {
        self.bin_at(phone.now())
    }

    /// [`Clock::bin`] at `now` (ms).
    pub fn bin_at(&self, now: i64) -> Vec<Binned> {
        let Some(s) = &self.store else {
            return Vec::new();
        };
        s.bin(COLLECTION)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|st| {
                let at = st.deleted_at?;
                if now - at >= BIN_DAYS * DAY_MS {
                    return None;
                }
                let record = Record::from_json_with_id(&st.data, &st.id, now)?;
                Some(Binned { record, at })
            })
            .collect()
    }

    /// Puts things from a backup's bin back in the recycle bin, each with when it was deleted (never live). One the
    /// store already has, live or binned, stays out. How many.
    pub fn put_in_bin(&mut self, phone: &dyn Phone, binned: &[Binned]) -> usize {
        let Some(s) = self.store.clone() else {
            return 0;
        };
        let now = phone.now();
        let mut n = 0;
        for b in binned {
            let id = b.record.id.as_str();
            if s.get(COLLECTION, id).ok().flatten().is_some() {
                continue;
            }
            if s.put(COLLECTION, id, Value::Object(data(&b.record.item)), now)
                .is_ok()
                && s.delete(COLLECTION, id, b.at).is_ok()
            {
                n += 1;
            } else {
                phone.log("store: a binned record wasn't kept");
            }
        }
        if !binned.is_empty() {
            self.reload(phone);
        }
        n
    }

    /// Empties the recycle bin of Clock's things for good.
    pub fn empty_bin(&mut self, phone: &dyn Phone) {
        let now = phone.now();
        if let Some(s) = &self.store {
            for b in s.bin(COLLECTION).unwrap_or_default() {
                // past the 30 days, so they're gone from the bin at once
                let _ = s.delete(COLLECTION, &b.id, now - BIN_DAYS * DAY_MS - 1);
            }
            let _ = s.empty_bin(now, false);
        }
    }

    /// Keeps the settings (device-protected storage).
    pub fn save_settings(&self, phone: &dyn Phone) {
        save_settings(phone, &self.settings);
    }

    /// Keeps the state (device-protected storage), with the groups that are off.
    pub fn save_state(&mut self, phone: &dyn Phone) {
        if self.store.is_some() {
            self.state.off_groups = self.off_groups();
        }
        save_state(phone, &self.state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::Fake;

    #[test]
    fn state_round_trips() {
        let mut s = State::default();
        s.snoozes.insert("a".into(), Snooze { until: 5, done: 2 });
        s.missed = Some(("b".into(), 7));
        s.rang_off.insert("c".into());
        s.asked = true;
        s.presets_made = true;
        s.awake.insert("a".into(), 9);
        s.awake_count.insert("a".into(), 2);
        s.awake_again.insert("a".into(), 11);
        assert_eq!(State::from_json(&s.to_json()), s);
        assert_eq!(State::from_json("nonsense"), State::default());
    }

    #[test]
    fn ids_are_uuids_with_the_prefix() {
        let a = new_id(None);
        assert_eq!(a.len(), 36);
        assert_eq!(a.chars().nth(14), Some('4'));
        assert_ne!(a, new_id(None));
        assert!(new_id(Some("dev_abcdefgh.")).starts_with("dev_abcdefgh."));
    }

    #[test]
    fn alarms_keep_in_the_store_and_the_bin() {
        let dir = tempfile::tempdir().unwrap();
        let phone = Fake::new();
        let mut c = Clock::open(&phone, Some(dir.path()));
        let mut a = Alarm::new(phone.now());
        a.label = "Work".into();
        c.put_alarm(&phone, "a1", a.clone());
        let c2 = Clock::open(&phone, Some(dir.path()));
        assert_eq!(c2.alarm("a1").map(|x| x.label.as_str()), Some("Work"));
        c.delete(&phone, "a1", true);
        assert!(c.alarm("a1").is_none());
        assert_eq!(c.bin(&phone).len(), 1);
        c.put_back(&phone, "a1");
        assert!(c.alarm("a1").is_some());
        // with the bin off it's gone at once, and never shows in the bin
        c.delete(&phone, "a1", false);
        assert!(c.bin(&phone).is_empty());
    }

    #[test]
    fn locked_copy_reads_back_and_rang_off_applies_after_unlock() {
        let dir = tempfile::tempdir().unwrap();
        let phone = Fake::new();
        let mut c = Clock::open(&phone, Some(dir.path()));
        let mut a = Alarm::new(phone.now());
        a.hour = 6;
        c.put_alarm(&phone, "once", a);
        let copy = locked_copy(&c.records);
        phone.device_write(LOCKED_FILE, copy.as_bytes()).unwrap();
        let v: Value = serde_json::from_str(&copy).unwrap();
        assert_eq!(v[0]["id"], "once");
        assert_eq!(v[0]["kind"], "alarm");
        // locked: the store can't be read; a one-off that rang is remembered
        phone.locked.set(true);
        let mut locked = Clock::open(&phone, Some(dir.path()));
        assert!(!locked.has_store());
        let mut off = locked.alarm("once").cloned().unwrap();
        off.on = false;
        locked.put_alarm(&phone, "once", off);
        locked.save_state(&phone);
        // unlocked: it's off in the real list
        phone.locked.set(false);
        let c3 = Clock::open(&phone, Some(dir.path()));
        assert!(!c3.alarm("once").unwrap().on);
        assert!(c3.state.rang_off.is_empty());
    }
}
