//! Plenty Connect for Clock (0.20.4's `ClockSync` and `ClockSettingsSync`), through Plenty Core's client and engine:
//!
//! - **What goes and comes** is the collection `alarms`, through [`ClockSource`]: Plenty Core's store, with the four
//!   "What this app sends" switches honoured both ways (a kind that's off is neither sent nor taken), and only your
//!   own things taken (alarms, timers and cities are never shared).
//! - **Clock's settings** travel as 0.20.4 sent them: one `settings` record per phone in `alarms`, the newest from
//!   any of your phones used here ([`after_pull`], [`before_push`]); never this phone's own settings or a secret.
//!   (0.20.4 turned Plenty Core's own settings copy off for Clock, and so does this.)
//! - **Doubles** made one ([`remove_doubles`]): two phones that started with the same saved timers keep one.
//! - **One sync** ([`sync_once`]): your things back from an old install, what's new on the server, the settings, the
//!   doubles, then what changed here. The caller plans every ring again afterwards.

use plenty_model::record::{Change, Record as Incoming};
use plenty_model::source::{FileHash, Ledger, Pending, SourceError, SyncSource};
use plenty_store::Store;
use plenty_sync::{Client, Engine, Report, SyncError};
use serde_json::{Map, Value};

use clock::record::{data, Item, Kind, Record};
use clock::sync::{SendKind, Sends};

use crate::keep::COLLECTION;
use crate::phone::Phone;
use crate::takeover::keys;

/// How often to sync unless chosen (minutes).
pub const EVERY: i64 = 15;
/// A sync isn't started again within this long of the last, unless asked for (0.20.4's minute).
pub const AT_MOST_EVERY_MS: i64 = 60_000;
/// "A few seconds after a change".
pub const SOON_SECONDS: i64 = 10;
/// The background job's name.
pub const JOB: &str = "sync";
/// The background job that runs every so often.
pub const JOB_EVERY: &str = "sync_every";

fn get(store: &Store, key: &str) -> Option<String> {
    Ledger::get(store, key).ok().flatten()
}

fn put(store: &Store, key: &str, value: &str) {
    let _ = Ledger::put(store, key, value);
}

/// The four switches, as kept (all on unless turned off).
pub fn sends(store: &Store) -> Sends {
    let mut s = Sends::default();
    for k in SendKind::ALL {
        if get(store, &format!("{}{}", keys::SENDS, k.key())).as_deref() == Some("0") {
            s.set(k, false);
        }
    }
    s
}

/// Turns a switch on or off. Turned on again, the next pull starts from the beginning, so what was left on the
/// server meanwhile comes down.
pub fn set_sends(store: &Store, kind: SendKind, on: bool) {
    put(
        store,
        &format!("{}{}", keys::SENDS, kind.key()),
        if on { "1" } else { "0" },
    );
    if on {
        let _ = Ledger::remove(store, keys::PULL);
    }
}

/// The switch a page key (`kind:alarms`) names.
pub fn send_kind(key: &str) -> Option<SendKind> {
    let k = key.strip_prefix("kind:").unwrap_or(key);
    SendKind::ALL.into_iter().find(|s| s.key() == k)
}

/// How often to sync, in minutes.
pub fn minutes(store: &Store) -> i64 {
    get(store, keys::MINUTES)
        .and_then(|m| m.parse().ok())
        .filter(|m| plenty_ui::settings::INTERVALS.contains(m))
        .unwrap_or(EVERY)
}

/// Sets how often (one of the page's choices).
pub fn set_minutes(store: &Store, m: i64) {
    if plenty_ui::settings::INTERVALS.contains(&m) {
        put(store, keys::MINUTES, &m.to_string());
    }
}

/// When the last sync finished (ms), or 0.
pub fn last(store: &Store) -> i64 {
    get(store, keys::LAST)
        .and_then(|m| m.parse().ok())
        .unwrap_or(0)
}

/// The last sync's problem, as it came.
pub fn problem(store: &Store) -> Option<String> {
    get(store, keys::PROBLEM).filter(|p| !p.is_empty())
}

fn note(store: &Store, now: i64, problem: Option<&str>) {
    if problem.is_none() {
        put(store, keys::LAST, &now.to_string());
    }
    match problem {
        Some(p) => put(store, keys::PROBLEM, p),
        None => {
            let _ = Ledger::remove(store, keys::PROBLEM);
        }
    }
}

/// Clock's records as Plenty Core's engine sees them: the store, with the four switches honoured both ways and only
/// this person's own things taken.
pub struct ClockSource<'a> {
    /// The store.
    pub store: &'a Store,
    /// The switches.
    pub sends: Sends,
    /// Your person id on the server (things of anyone else's aren't taken).
    pub me: Option<String>,
}

impl ClockSource<'_> {
    fn kind_of(&self, data: Option<&Value>, id: &str) -> Option<Kind> {
        let from = |v: &Value| v.get("kind").and_then(Value::as_str).and_then(Kind::parse);
        data.and_then(from).or_else(|| {
            // a delete carries no data: the kind of what's here
            self.store
                .get(COLLECTION, id)
                .ok()
                .flatten()
                .and_then(|s| from(&s.data))
        })
    }

    fn allowed(&self, data: Option<&Value>, id: &str) -> bool {
        self.kind_of(data, id).is_some_and(|k| self.sends.allows(k))
    }
}

impl SyncSource for ClockSource<'_> {
    fn collections(&self) -> Vec<String> {
        vec![COLLECTION.to_string()]
    }

    fn pending(&self, collection: &str) -> Result<Vec<Pending>, SourceError> {
        Ok(self
            .store
            .pending(collection)?
            .into_iter()
            .filter(|p| self.allowed(p.change.data.as_ref(), &p.change.id))
            .collect())
    }

    fn sent(&self, collection: &str, id: &str, rev: i64, mark: u64) -> Result<(), SourceError> {
        self.store.sent(collection, id, rev, mark)
    }

    fn apply(&self, record: &Incoming) -> Result<(), SourceError> {
        if record.c != COLLECTION {
            return Ok(());
        }
        // yours only: alarms, timers and cities are never shared
        if let Some(me) = &self.me {
            if !record.owner.is_empty() && record.owner != *me {
                return Ok(());
            }
        }
        let data = (!record.data.is_null()).then_some(&record.data);
        if !self.allowed(data, &record.id) {
            return Ok(());
        }
        self.store.apply(record)
    }

    fn open_file(&self, hash: &FileHash) -> Result<Box<dyn std::io::Read + Send>, SourceError> {
        self.store.open_file(hash)
    }

    fn save_file(&self, hash: &FileHash, data: &mut dyn std::io::Read) -> Result<(), SourceError> {
        self.store.save_file(hash, data)
    }

    fn stays_here(&self, change: &Change) -> bool {
        self.store.stays_here(change)
    }
}

/// The settings records in the store: (id, changed, values).
fn settings_records(store: &Store, now: i64) -> Vec<(String, i64, Map<String, Value>)> {
    store
        .list(COLLECTION)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|s| {
            let r = Record::from_json_with_id(&s.data, &s.id, now)?;
            match r.item {
                Item::Settings(x) => Some((r.id, x.changed, x.values)),
                _ => None,
            }
        })
        .collect()
}

/// Newer settings from another of your phones are used here (0.20.4's `afterPull`); older records from other phones
/// are forgotten on this phone. True when settings were taken (plan the rings again).
pub fn after_pull(phone: &dyn Phone, store: &Store) -> bool {
    let now = phone.now();
    let own = get(store, keys::OWN);
    let records = settings_records(store, now);
    let Some(newest) = records.iter().max_by_key(|r| r.1).cloned() else {
        return false;
    };
    let applied: i64 = get(store, keys::APPLIED)
        .and_then(|a| a.parse().ok())
        .unwrap_or(0);
    let mut took = false;
    if Some(&newest.0) != own.as_ref() && newest.1 > applied {
        let mut s = crate::keep::load_settings(phone);
        s.apply(&newest.2);
        crate::keep::save_settings(phone, &s);
        put(store, keys::APPLIED, &newest.1.to_string());
        // what's here now is what was applied: not sent back as a change of this phone's
        put(store, keys::SENT, &Value::Object(s.snapshot()).to_string());
        took = true;
    }
    for (id, _, _) in records {
        if Some(&id) != own.as_ref() && id != newest.0 {
            let _ = store.forget(COLLECTION, &id);
        }
    }
    took
}

/// This phone's settings changed since they were last sent (or seen): its record goes up (0.20.4's `beforePush`).
pub fn before_push(phone: &dyn Phone, store: &Store, prefix: Option<&str>) {
    let now_ms = phone.now();
    let snapshot = crate::keep::load_settings(phone).snapshot();
    let text = Value::Object(snapshot.clone()).to_string();
    if get(store, keys::SENT).as_deref() == Some(text.as_str()) {
        return;
    }
    let own = get(store, keys::OWN)
        .filter(|id| {
            store
                .get(COLLECTION, id)
                .ok()
                .flatten()
                .is_some_and(|s| !s.deleted)
        })
        .unwrap_or_else(|| crate::keep::new_id(prefix));
    let item = Item::Settings(clock::record::SettingsRecord {
        values: snapshot,
        changed: now_ms,
        extra: Map::new(),
    });
    if store
        .put(COLLECTION, &own, Value::Object(data(&item)), now_ms)
        .is_ok()
    {
        put(store, keys::OWN, &own);
        put(store, keys::SENT, &text);
        put(store, keys::APPLIED, &now_ms.to_string());
    }
}

/// Doubles made one (0.20.4's `removeDoubles`): saved timers of the same length and name, cities in the same time
/// zone, groups of the same name, the very same alarm. The one the server has had longest is kept; alarms in a
/// removed group move to the one kept. Returns how many went.
pub fn remove_doubles(store: &Store, now: i64) -> usize {
    let live: Vec<(Record, i64)> = store
        .list(COLLECTION)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|s| Some((Record::from_json_with_id(&s.data, &s.id, now)?, s.rev)))
        .collect();
    let key_of = |r: &Record| -> Option<String> {
        match &r.item {
            Item::Timer(t) => Some(format!("t|{}|{}", t.seconds, t.label.trim().to_lowercase())),
            Item::City(c) => Some(format!("c|{}", c.zone)),
            Item::Group(g) => Some(format!("g|{}", g.name.trim().to_lowercase())),
            Item::Alarm(a) => {
                let mut a = a.clone();
                a.set_at = 0;
                a.skip_until = 0;
                Some(format!("a|{}", Value::Object(data(&Item::Alarm(a)))))
            }
            _ => None,
        }
    };
    let mut groups: std::collections::BTreeMap<String, Vec<(String, i64)>> = Default::default();
    for (r, rev) in &live {
        if let Some(k) = key_of(r) {
            groups.entry(k).or_default().push((r.id.clone(), *rev));
        }
    }
    let mut n = 0;
    let mut moves: std::collections::BTreeMap<String, String> = Default::default();
    for (key, mut same) in groups {
        if same.len() < 2 {
            continue;
        }
        // the one the server has had longest (sent, lowest rev), else the first by id
        same.sort_by_key(|(id, rev)| {
            (
                i64::from(*rev == 0),
                if *rev == 0 { i64::MAX } else { *rev },
                id.clone(),
            )
        });
        let Some((keep, _)) = same.first().cloned() else {
            continue;
        };
        for (gone, rev) in same.into_iter().skip(1) {
            if key.starts_with("g|") {
                moves.insert(gone.clone(), keep.clone());
            }
            let _ = if rev == 0 {
                store.forget(COLLECTION, &gone)
            } else {
                // past the bin's 30 days: the server hears, the bin doesn't show a double
                store.delete(
                    COLLECTION,
                    &gone,
                    now - plenty_store::BIN_DAYS * 86_400_000 - 1,
                )
            };
            n += 1;
        }
    }
    if !moves.is_empty() {
        for (r, _) in &live {
            if let Item::Alarm(a) = &r.item {
                if let Some(to) = moves.get(&a.group) {
                    let mut a = a.clone();
                    a.group = to.clone();
                    let _ = store.put(COLLECTION, &r.id, Value::Object(data(&Item::Alarm(a))), now);
                }
            }
        }
    }
    n
}

/// What one sync did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Outcome {
    /// The engine's report.
    pub report: Report,
    /// Settings came from another phone.
    pub settings_taken: bool,
    /// Doubles made one.
    pub doubles: usize,
    /// The problem, in words to show (None: it worked).
    pub problem: Option<String>,
}

impl Outcome {
    /// Anything here changed (plan every ring again, redraw).
    pub fn changed(&self) -> bool {
        self.report.received > 0 || self.settings_taken || self.doubles > 0
    }
}

fn not_kept(report: &Report) -> Option<String> {
    if report.failed == 0 {
        return None;
    }
    let n = i64::try_from(report.failed).unwrap_or(i64::MAX);
    let mut why: Vec<String> = report.problems.iter().map(|p| p.words()).collect();
    why.dedup();
    why.truncate(2);
    let mut text = crate::count("clk_sync_not_kept", n);
    if !why.is_empty() {
        text.push(' ');
        text.push_str(&why.join(" "));
    }
    Some(text)
}

/// One sync, start to finish (0.20.4's order): your things back from an old install, what's new on the server, the
/// newest settings, doubles made one, this phone's settings, then everything waiting here. `phone` is only asked
/// for the time and the settings file. Blocking: never on the screen's thread. Plan every ring again after.
pub fn sync_once(phone: &dyn Phone, client: &Client, store: &Store) -> Outcome {
    let mut out = Outcome::default();
    if !client.is_joined() {
        return out;
    }
    let source = ClockSource {
        store,
        sends: sends(store),
        me: client.person_id(),
    };
    let result = (|| -> Result<(), SyncError> {
        if let Some(prefix) = client.prefix() {
            let restore = plenty_store::StoreRestore {
                store,
                prefix,
                collections: vec![COLLECTION.to_string()],
            };
            client.restore(&restore)?;
        }
        let engine = Engine::new(client, &source);
        engine.pull(&mut out.report)?;
        if source.sends.settings {
            out.settings_taken = after_pull(phone, store);
        }
        out.doubles = remove_doubles(store, phone.now());
        if source.sends.settings {
            before_push(phone, store, client.prefix().as_deref());
        }
        engine.push(&mut out.report)?;
        Ok(())
    })();
    out.problem = match result {
        Ok(()) => not_kept(&out.report),
        Err(e) => Some(e.message),
    };
    note(store, phone.now(), out.problem.as_deref());
    phone.log(&format!(
        "sync: sent {}, received {}, failed {}",
        out.report.sent + out.report.deleted,
        out.report.received,
        out.report.failed
    ));
    out
}

/// Joined, with changes here waiting to be sent (whatever the switches say: a kind turned off just waits).
pub fn wants_soon(store: &Store) -> bool {
    get(store, "connect.device").is_some()
        && ClockSource {
            store,
            sends: sends(store),
            me: None,
        }
        .pending(COLLECTION)
        .is_ok_and(|p| !p.is_empty())
}

/// After leaving the server: everything here waits to go to the next one, and the pull starts again.
pub fn forget_server(store: &Store) {
    let _ = store.send_all_again(COLLECTION);
    for k in [
        keys::PULL,
        keys::LAST,
        keys::PROBLEM,
        keys::OWN,
        keys::APPLIED,
        keys::SENT,
    ] {
        let _ = Ledger::remove(store, k);
    }
}

/// The page's "What this app sends": (kind key, words, on).
pub fn kinds(store: &Store) -> Vec<(String, String, bool)> {
    let s = sends(store);
    SendKind::ALL
        .into_iter()
        .map(|k| (k.key().to_string(), k.words(), s.is_on(k)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::Fake;
    use serde_json::json;

    fn store() -> (tempfile::TempDir, Store) {
        let d = tempfile::tempdir().unwrap();
        let s = Store::open(d.path()).unwrap();
        (d, s)
    }

    fn incoming(id: &str, owner: &str, data: Value) -> Incoming {
        serde_json::from_value(json!({
            "c": "alarms", "id": id, "rev": 5, "owner": owner, "share": "private", "data": data
        }))
        .unwrap()
    }

    #[test]
    fn switches_honoured_both_ways_and_yours_only() {
        let (_d, s) = store();
        s.put(
            COLLECTION,
            "t1",
            json!({"kind": "timer", "label": "", "seconds": 60, "order": 0}),
            0,
        )
        .unwrap();
        s.put(
            COLLECTION,
            "a1",
            json!({"kind": "alarm", "hour": 6, "minute": 0}),
            0,
        )
        .unwrap();
        set_sends(&s, SendKind::Timers, false);
        let src = ClockSource {
            store: &s,
            sends: sends(&s),
            me: Some("p1".into()),
        };
        let ids: Vec<String> = src
            .pending(COLLECTION)
            .unwrap()
            .into_iter()
            .map(|p| p.change.id)
            .collect();
        assert_eq!(ids, vec!["a1"]);
        // a timer from the server isn't taken while its switch is off
        src.apply(&incoming(
            "t2",
            "p1",
            json!({"kind": "timer", "seconds": 30}),
        ))
        .unwrap();
        assert!(s.get(COLLECTION, "t2").unwrap().is_none());
        // someone else's alarm isn't taken; yours is
        src.apply(&incoming("a2", "p2", json!({"kind": "alarm", "hour": 7})))
            .unwrap();
        assert!(s.get(COLLECTION, "a2").unwrap().is_none());
        src.apply(&incoming("a3", "p1", json!({"kind": "alarm", "hour": 7})))
            .unwrap();
        assert!(s.get(COLLECTION, "a3").unwrap().is_some());
        // a delete of a timer here is held back too
        s.delete(COLLECTION, "t1", 5).unwrap();
        let src = ClockSource {
            store: &s,
            sends: sends(&s),
            me: None,
        };
        assert!(src
            .pending(COLLECTION)
            .unwrap()
            .iter()
            .all(|p| p.change.id != "t1"));
        // on again: the pull starts over
        Ledger::put(&s, keys::PULL, "40").unwrap();
        set_sends(&s, SendKind::Timers, true);
        assert!(Ledger::get(&s, keys::PULL).unwrap().is_none());
        assert_eq!(kinds(&s).len(), 4);
        assert_eq!(send_kind("kind:cities"), Some(SendKind::WorldClocks));
    }

    #[test]
    fn settings_newest_wins_and_this_phones_own_stay() {
        let (_d, s) = store();
        let phone = Fake::new();
        let mut set = crate::keep::load_settings(&phone);
        set.set("snooze", &json!(5)).unwrap();
        set.set("alarm_sound", &json!("content://media/9")).unwrap();
        crate::keep::save_settings(&phone, &set);
        before_push(&phone, &s, Some("dev_a."));
        let own = Ledger::get(&s, keys::OWN).unwrap().unwrap();
        assert!(own.starts_with("dev_a."));
        let mine = s.get(COLLECTION, &own).unwrap().unwrap();
        assert_eq!(mine.data["values"]["snooze"], 5);
        assert!(mine.data["values"].get("alarm_sound").is_none());
        // nothing changed: nothing new goes
        let before = plenty_model::source::SyncSource::pending(&s, COLLECTION)
            .unwrap()
            .len();
        before_push(&phone, &s, Some("dev_a."));
        assert_eq!(
            plenty_model::source::SyncSource::pending(&s, COLLECTION)
                .unwrap()
                .len(),
            before
        );
        // another phone's newer settings come: used here, sounds stay
        s.put(COLLECTION, "dev_b.s", json!({"kind": "settings", "values": {"snooze": 20, "alarm_sound": ""}, "changed": phone.now() + 10}), 0).unwrap();
        s.put(
            COLLECTION,
            "dev_c.s",
            json!({"kind": "settings", "values": {"snooze": 1}, "changed": 1}),
            0,
        )
        .unwrap();
        assert!(after_pull(&phone, &s));
        let now = crate::keep::load_settings(&phone);
        assert_eq!(now.int("snooze"), 20);
        assert_eq!(now.text("alarm_sound"), "content://media/9");
        // the old one from a third phone is forgotten; taken once only
        assert!(s.get(COLLECTION, "dev_c.s").unwrap().is_none());
        assert!(!after_pull(&phone, &s));
    }

    #[test]
    fn doubles_made_one() {
        let (_d, s) = store();
        let t = json!({"kind": "timer", "label": "Eggs", "seconds": 420, "order": 0});
        s.put(COLLECTION, "new", t.clone(), 0).unwrap();
        s.put(COLLECTION, "old", t, 0).unwrap();
        s.sent(COLLECTION, "old", 3, 100).unwrap();
        s.put(
            COLLECTION,
            "g1",
            json!({"kind": "group", "name": "Work", "on": true, "order": 0}),
            0,
        )
        .unwrap();
        s.put(
            COLLECTION,
            "g2",
            json!({"kind": "group", "name": "work", "on": true, "order": 1}),
            0,
        )
        .unwrap();
        s.put(
            COLLECTION,
            "a",
            json!({"kind": "alarm", "hour": 6, "minute": 0, "group": "g2"}),
            0,
        )
        .unwrap();
        assert_eq!(remove_doubles(&s, 1_000), 2);
        let ids: Vec<String> = s
            .list(COLLECTION)
            .unwrap()
            .into_iter()
            .map(|r| r.id)
            .collect();
        assert_eq!(ids, vec!["a", "g1", "old"]);
        assert_eq!(s.get(COLLECTION, "a").unwrap().unwrap().data["group"], "g1");
    }

    #[test]
    fn a_change_here_syncs_soon_once_joined() {
        let d = tempfile::tempdir().unwrap();
        let phone = Fake::new();
        let mut c = crate::keep::Clock::open(&phone, Some(d.path()));
        let mut a = clock::record::Alarm::new(phone.now());
        a.hour = 6;
        c.put_alarm(&phone, "a", a);
        crate::plan::replan(&phone, &mut c);
        assert!(phone.jobs.borrow().is_empty());
        let s = c.store().unwrap();
        Ledger::put(s.as_ref(), "connect.device", "dev_12345678").unwrap();
        crate::plan::replan(&phone, &mut c);
        assert_eq!(phone.jobs.borrow().as_slice(), ["sync in 10"]);
    }

    #[test]
    fn leaving_sends_everything_again_next_time() {
        let (_d, s) = store();
        s.put(COLLECTION, "a", json!({"kind": "alarm"}), 0).unwrap();
        s.sent(COLLECTION, "a", 4, 100).unwrap();
        Ledger::put(&s, keys::PULL, "9").unwrap();
        forget_server(&s);
        assert_eq!(
            plenty_model::source::SyncSource::pending(&s, COLLECTION)
                .unwrap()
                .len(),
            1
        );
        assert!(Ledger::get(&s, keys::PULL).unwrap().is_none());
        assert_eq!(minutes(&s), 15);
        set_minutes(&s, 60);
        assert_eq!(minutes(&s), 60);
        set_minutes(&s, 7);
        assert_eq!(minutes(&s), 60);
    }
}
