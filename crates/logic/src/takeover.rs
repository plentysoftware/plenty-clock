//! The takeover of 0.20.4's data (the handover's §9): the first time the store opens after the update, everything
//! the Kotlin app kept is read once, checked, and moved into Plenty Core's store and Clock's own files, so the alarms
//! are planned from it straight away (this runs inside [`crate::keep::Clock::open`], before anything plans, so the
//! update itself never cancels an alarm). The old files are only read, never changed: they're left where they are,
//! as Calculator's takeover leaves 0.20.4's.
//!
//! What's read, and where it goes:
//!
//! | 0.20.4 | Here |
//! |---|---|
//! | `files/clock.json` (every item with `rev`, `dirty`, `deleted`) | the store, ids and revs unchanged, waiting changes still waiting |
//! | `files/plenty_recycle_bin.json`, kind `clock` | the store's bin, with the time each went in |
//! | `plenty_clock` (device storage) | Clock's settings |
//! | `plenty_clock_timers` › `list` | the running timers, as they were |
//! | `plenty_clock_stopwatch`, `plenty_clock_intervals` (times since the phone started) | the stopwatch and interval timer, in the phone's clock |
//! | `plenty_clock_snooze` | the snoozes (`<id>` when, `n_<id>` how many) |
//! | `plenty_clock_awake` | how often "Are you awake?" has asked (`n_<id>`) |
//! | `plenty_clock_locked` | one-offs that rang while locked, the ringing screen's colours |
//! | `plenty_connect`, `plenty_connect_pull` › `clock`, `plenty_connect_app` | Plenty Core's own takeover (no rejoin), the pull mark, how often and what's sent |
//! | `plenty_clock_sync` | the settings record's state (`own`, `applied`, `sent`) |
//! | `plenty_clock_ha` + its Keystore key | left as it is: Plenty Core's secret store reads the same format ([`HA_TOKEN`]) |
//! | `Prefs` | the look, region and App lock, handed back for the app's own file |
//!
//! `plenty_clock_set` and `plenty_clock_reminders` only say what 0.20.4 had set with Android: the plan here sets
//! everything again. `plenty_clock_weather` is fetched again.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use clock::record::{Record, BIN};
use clock::settings::Settings;
use clock::stopwatch::Stopwatch;
use plenty_model::source::Ledger;
use plenty_store::takeover::{read_bin, read_prefs, Pref};
use plenty_store::{Store, TakenIn};
use serde_json::{Map, Value};

use crate::keep::{Snooze, State, COLLECTION};
use crate::phone::Phone;

/// The store's note that the takeover has been done (or wasn't needed).
pub const DONE: &str = "clock.taken_over";
/// The most `clock.json` may be (anything bigger isn't Clock's).
pub const MAX_FILE: usize = 16 * 1024 * 1024;
/// Where 0.20.4 sealed the Home Assistant token: Plenty Core's secret store reads it as it is (file, alias, entry).
pub const HA_TOKEN: (&str, &str, &str) = ("plenty_clock_ha", "plenty_clock_ha", "sealed");

/// Clock's Plenty Connect details in the store's ledger (beside Plenty Core's own `connect.*`).
pub mod keys {
    /// How often to sync, in minutes.
    pub const MINUTES: &str = "clock.sync_minutes";
    /// When the last sync finished (ms).
    pub const LAST: &str = "clock.last_sync";
    /// The last sync's problem, as it came.
    pub const PROBLEM: &str = "clock.last_problem";
    /// "What this app sends": `clock.sends.alarms` and the others, "0" when off.
    pub const SENDS: &str = "clock.sends.";
    /// This phone's settings record's id.
    pub const OWN: &str = "clock.settings_own";
    /// The newest settings record's `changed` that was used here.
    pub const APPLIED: &str = "clock.settings_applied";
    /// The settings as last sent (or seen), to know when they changed.
    pub const SENT: &str = "clock.settings_sent";
    /// The pull mark Plenty Core's engine keeps for the collection.
    pub const PULL: &str = "connect.pull.alarms";
}

/// What the takeover found, for the app (the parts that aren't the logic's to keep) and for the tests.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Taken {
    /// Records brought into the store (bin entries included).
    pub records: usize,
    /// Of them, in the bin.
    pub binned: usize,
    /// Settings found in `plenty_clock`.
    pub settings: usize,
    /// Running timers carried on.
    pub timers: usize,
    /// Snoozes still to ring.
    pub snoozes: usize,
    /// The phone was joined to Plenty Connect (and still is).
    pub joined: bool,
    /// The shared settings (`Prefs`), as plain values, for the app's own file.
    pub shared: Map<String, Value>,
}

fn old_file(path: &Path, max: usize) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    if usize::try_from(meta.len()).unwrap_or(usize::MAX) > max {
        return None;
    }
    std::fs::read_to_string(path).ok()
}

/// One `shared_prefs` file, from the first of `dirs` that has it.
fn prefs(dirs: &[PathBuf], name: &str) -> BTreeMap<String, Pref> {
    for d in dirs {
        let path = d.join("shared_prefs").join(format!("{name}.xml"));
        if let Some(text) = old_file(&path, plenty_store::takeover::MAX_BYTES) {
            if let Ok(p) = read_prefs(&text) {
                return p;
            }
        }
    }
    BTreeMap::new()
}

fn plain(p: &BTreeMap<String, Pref>) -> Map<String, Value> {
    p.iter().map(|(k, v)| (k.clone(), v.plain())).collect()
}

fn long(p: &BTreeMap<String, Pref>, key: &str) -> i64 {
    match p.get(key) {
        Some(Pref::Long(n)) => *n,
        Some(Pref::Int(n)) => i64::from(*n),
        Some(Pref::Text(t)) => t.parse().unwrap_or(0),
        _ => 0,
    }
}

fn text<'a>(p: &'a BTreeMap<String, Pref>, key: &str) -> Option<&'a str> {
    match p.get(key) {
        Some(Pref::Text(t)) => Some(t.as_str()),
        _ => None,
    }
}

/// Whether 0.20.4 left anything here to take.
pub fn left_behind(app_dir: &Path, device_dir: Option<&Path>) -> bool {
    let mut places = vec![app_dir.join("files").join("clock.json")];
    places.push(app_dir.join("shared_prefs").join("plenty_clock.xml"));
    if let Some(d) = device_dir.and_then(Path::parent) {
        places.push(d.join("shared_prefs").join("plenty_clock.xml"));
    }
    places.iter().any(|p| p.exists())
}

/// Whether the takeover is still to do for this store.
pub fn needed(store: &Store) -> bool {
    Ledger::get(store, DONE).ok().flatten().is_none()
}

/// Notes that there's nothing to take over (a new install): never looked for again.
pub fn mark_done(store: &Store) {
    let _ = Ledger::put(store, DONE, "1");
}

/// The records in `clock.json`, as the store should take them in.
fn items(text: &str, now: i64) -> Vec<TakenIn> {
    let v: Value = serde_json::from_str(text).unwrap_or(Value::Null);
    let Some(list) = v.get("items").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for o in list {
        let Some(r) = Record::from_json(o, now) else {
            continue;
        };
        // the data as it was, every field kept (the engine's shape, which keeps fields it doesn't know)
        let data = r.to_json(false);
        let mut data = data.as_object().cloned().unwrap_or_default();
        data.remove("id");
        out.push(TakenIn {
            collection: COLLECTION.into(),
            id: r.id.clone(),
            rev: r.rev.max(0),
            deleted: r.deleted,
            deleted_at: None,
            // a delete is only ever kept while it waits to be sent; anything else waits if it was dirty
            waiting: r.dirty || r.deleted,
            data: Value::Object(data),
        });
    }
    out
}

/// Takes over 0.20.4's data into `store` and Clock's own files, if it's still to do. `files` is the app's files
/// folder (the store's own). Returns what was found when something was taken.
pub fn run(phone: &dyn Phone, store: &Store, files: &Path) -> Option<Taken> {
    if !needed(store) {
        return None;
    }
    let app_dir = files.parent()?.to_path_buf();
    let device_dir = phone.device_dir();
    if !left_behind(&app_dir, device_dir.as_deref()) {
        mark_done(store);
        return None;
    }
    let taken = take(phone, store, &app_dir, device_dir.as_deref());
    mark_done(store);
    phone.log(&format!(
        "takeover: {} records ({} in the bin), {} settings, {} timers, {} snoozes",
        taken.records, taken.binned, taken.settings, taken.timers, taken.snoozes
    ));
    Some(taken)
}

fn take(phone: &dyn Phone, store: &Store, app_dir: &Path, device_dir: Option<&Path>) -> Taken {
    let now = phone.now();
    let mut taken = Taken::default();
    // device storage first (where 0.20.4 moved its small files), then the usual folder
    let mut dirs: Vec<PathBuf> = device_dir
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .into_iter()
        .collect();
    dirs.push(app_dir.to_path_buf());
    let usual = [app_dir.to_path_buf()];

    // 1. every item, ids and revs unchanged
    let mut ids = std::collections::BTreeSet::new();
    if let Some(text) = old_file(&app_dir.join("files").join("clock.json"), MAX_FILE) {
        for t in items(&text, now) {
            if store.take_in(&t).is_ok() {
                ids.insert(t.id.clone());
                taken.records += 1;
            }
        }
    }
    // 2. the bin's entries of kind `clock`: a copy of the thing as it was when deleted
    if let Some(Ok(bin)) = old_file(
        &app_dir.join("files").join(plenty_store::takeover::BIN_FILE),
        plenty_store::takeover::MAX_BYTES,
    )
    .map(|t| read_bin(&t))
    {
        for e in bin.into_iter().filter(|e| e.kind == BIN) {
            let Ok(v) = serde_json::from_str::<Value>(&e.data) else {
                continue;
            };
            let Some(r) = Record::from_json(&v, now) else {
                continue;
            };
            // a delete still waiting to be sent keeps waiting; anything else the server already knows (or never had)
            let (rev, waiting) = match store.get(COLLECTION, &r.id).ok().flatten() {
                Some(s) if s.deleted => (s.rev, true),
                // brought back or made again since: the live one stays
                Some(_) => continue,
                None => (0, false),
            };
            let data = r.to_json(false);
            let mut data = data.as_object().cloned().unwrap_or_default();
            data.remove("id");
            let t = TakenIn {
                collection: COLLECTION.into(),
                id: r.id.clone(),
                rev,
                deleted: true,
                deleted_at: Some(e.at),
                waiting,
                data: Value::Object(data),
            };
            if store.take_in(&t).is_ok() {
                if !ids.contains(&r.id) {
                    taken.records += 1;
                }
                taken.binned += 1;
            }
        }
    }

    // 3. Clock's settings
    let clock_prefs = plain(&prefs(&dirs, "plenty_clock"));
    taken.settings = clock_prefs.len();
    let settings = Settings::from_map(&clock_prefs);
    crate::keep::save_settings(phone, &settings);

    // 4. this phone's own running things
    let mut state = State {
        // someone who used 0.20.4 has seen first open, been asked for the permissions, and has their timers
        first_done: true,
        asked: true,
        presets_made: true,
        ..State::default()
    };
    let snooze = prefs(&dirs, "plenty_clock_snooze");
    for (k, v) in &snooze {
        if k.starts_with("n_") {
            continue;
        }
        let until = match v {
            Pref::Long(n) => *n,
            _ => 0,
        };
        if until > now {
            let done = long(&snooze, &format!("n_{k}")).clamp(0, 1000);
            state.snoozes.insert(k.clone(), Snooze { until, done });
        }
    }
    taken.snoozes = state.snoozes.len();
    let awake = prefs(&dirs, "plenty_clock_awake");
    for k in awake.keys() {
        if let Some(id) = k.strip_prefix("n_") {
            let n = long(&awake, k);
            if n > 0 {
                state.awake_count.insert(id.to_string(), n);
            }
        }
    }
    let locked = prefs(&dirs, "plenty_clock_locked");
    if let Some(Pref::Texts(off)) = locked.get("rang_off") {
        state.rang_off = off.iter().cloned().collect();
    }
    let colour = |k: &str, d: u32| match locked.get(k) {
        Some(Pref::Int(c)) => u32::from_ne_bytes(c.to_ne_bytes()) & 0xFF_FF_FF,
        _ => d,
    };
    state.bar = colour("bar", crate::BAR);
    state.accent = colour("accent", crate::ACCENT);
    let set = prefs(&dirs, "plenty_clock_set");
    if let Some(Pref::Texts(off)) = set.get("off_groups") {
        state.off_groups = off.iter().cloned().collect();
    }
    crate::keep::save_state(phone, &state);

    let timers = prefs(&dirs, "plenty_clock_timers");
    if let Some(list) = text(&timers, "list") {
        let running = clock::timers::list_from_text(list);
        taken.timers = running.len();
        if !running.is_empty() {
            crate::timers::save(phone, &running);
        }
    }
    // the stopwatch and the interval timer counted from when the phone started: moved to the phone's clock
    let boot = phone.since_boot_ms();
    let wall = |since_start: i64| now - (boot - since_start).max(0);
    let sw = prefs(&dirs, "plenty_clock_stopwatch");
    let started = long(&sw, "started");
    let before = long(&sw, "before").max(0);
    let laps: Vec<i64> = text(&sw, "laps")
        .unwrap_or("")
        .split(',')
        .filter_map(|x| x.trim().parse().ok())
        .take(clock::record::MAX_LAPS)
        .collect();
    if started > 0 || before > 0 || !laps.is_empty() {
        let s = Stopwatch {
            started: if started > 0 && boot > 0 {
                wall(started).max(1)
            } else {
                0
            },
            before,
            laps,
        };
        crate::timers::save_stopwatch(phone, &s);
    }
    let iv = prefs(&dirs, "plenty_clock_intervals");
    let iv_started = long(&iv, "started");
    if iv_started > 0 && boot > 0 {
        crate::timers::put_interval(
            phone,
            wall(iv_started),
            long(&iv, "work"),
            long(&iv, "rest"),
            long(&iv, "rounds"),
        );
    }

    // 5. Plenty Connect: Plenty Core's own takeover of the join, then Clock's own notes
    let connect = plain(&prefs(&usual, "plenty_connect"));
    let old: BTreeMap<String, Value> = connect.into_iter().collect();
    if plenty_sync::client::take_over(store, &old).unwrap_or(0) > 0 {
        taken.joined = old.contains_key("device");
    }
    let restore: BTreeMap<String, Value> = plain(&prefs(&usual, "plenty_connect_restore"))
        .into_iter()
        .collect();
    let _ = plenty_sync::restore::take_over(store, &restore);
    let pull = prefs(&usual, "plenty_connect_pull");
    let since = long(&pull, "clock");
    if since > 0 {
        let _ = Ledger::put(store, keys::PULL, &since.to_string());
    }
    let app = prefs(&usual, "plenty_connect_app");
    let minutes = long(&app, "sync_minutes");
    if minutes > 0 {
        let _ = Ledger::put(store, keys::MINUTES, &minutes.to_string());
    }
    let last = long(&app, "last_sync");
    if last > 0 {
        let _ = Ledger::put(store, keys::LAST, &last.to_string());
    }
    if let Some(p) = text(&app, "last_problem") {
        let _ = Ledger::put(store, keys::PROBLEM, p);
    }
    // 0.20.4 had one switch for everything Clock sends: off there is all four off here
    if let Some(Pref::Bool(false)) = app.get("send_alarms") {
        for k in clock::sync::SendKind::ALL {
            let _ = Ledger::put(store, &format!("{}{}", keys::SENDS, k.key()), "0");
        }
    }
    let sync = prefs(&usual, "plenty_clock_sync");
    if let Some(own) = text(&sync, "own") {
        let _ = Ledger::put(store, keys::OWN, own);
    }
    let applied = long(&sync, "applied");
    if applied > 0 {
        let _ = Ledger::put(store, keys::APPLIED, &applied.to_string());
    }
    if let Some(sent) = text(&sync, "sent") {
        let _ = Ledger::put(store, keys::SENT, sent);
    }

    // 6. the look, region and App lock, for the app's own file
    taken.shared = plain(&prefs(&usual, plenty_store::takeover::MAIN_PREFS));
    taken
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::Fake;

    const CLOCK_JSON: &str = r#"{"app":"clock","v":1,"items":[
      {"kind":"alarm","hour":6,"minute":30,"days":[1,2,3,4,5],"label":"Work","on":true,"sound":"","soundName":"","vibrate":true,"snooze":0,"setAt":1,"skipUntil":0,"type":"wake","sleepMinutes":480,"bedtime":true,"date":"","group":"dev_aaaaaaaa.g1","challenge":"default","awake":"default","readout":"default","holidays":true,"lights":false,"pattern":"","scene":"","sceneName":"","futureField":7,"id":"dev_aaaaaaaa.a1","rev":12,"dirty":false,"deleted":false},
      {"kind":"alarm","hour":9,"minute":0,"days":[],"label":"","on":true,"id":"dev_aaaaaaaa.a2","rev":3,"dirty":true,"deleted":false},
      {"kind":"group","name":"Weekends","on":false,"order":1,"id":"dev_aaaaaaaa.g1","rev":4,"dirty":false,"deleted":false},
      {"kind":"timer","label":"Eggs","seconds":420,"order":2,"repeat":false,"id":"t1","rev":0,"dirty":true,"deleted":false},
      {"kind":"city","zone":"Europe/London","name":"London","order":0,"id":"dev_aaaaaaaa.c1","rev":9,"dirty":true,"deleted":true},
      {"kind":"settings","values":{"snooze":7},"changed":5,"id":"dev_aaaaaaaa.s1","rev":2,"dirty":false,"deleted":false}
    ]}"#;

    const BIN_JSON: &str = r#"[
      {"id":"b1","kind":"clock","title":"London","detail":"World","at":1000,"data":"{\"kind\":\"city\",\"zone\":\"Europe/London\",\"name\":\"London\",\"order\":0,\"id\":\"dev_aaaaaaaa.c1\"}"},
      {"id":"b2","kind":"clock","title":"Gym","detail":"5:00","at":2000,"data":"{\"kind\":\"alarm\",\"hour\":5,\"minute\":0,\"days\":[],\"label\":\"Gym\",\"on\":true,\"id\":\"old1\"}"},
      {"id":"b3","kind":"calc_history","title":"x","detail":"","at":3000,"data":"{}"}
    ]"#;

    fn xml(body: &str) -> String {
        format!("<?xml version='1.0' encoding='utf-8' standalone='yes' ?>\n<map>\n{body}\n</map>")
    }

    fn write(dir: &Path, name: &str, text: &str) {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join(name), text).unwrap();
    }

    /// A phone with 0.20.4's files: the app folder, device storage beside it.
    fn old_phone(now: i64) -> (tempfile::TempDir, Fake, PathBuf) {
        let root = tempfile::tempdir().unwrap();
        let app = root.path().join("app");
        let dev = root.path().join("dev");
        let files = app.join("files");
        write(&files, "clock.json", CLOCK_JSON);
        write(&files, "plenty_recycle_bin.json", BIN_JSON);
        let dp = dev.join("shared_prefs");
        write(
            &dp,
            "plenty_clock.xml",
            &xml(
                r#"<int name="snooze" value="7" /><boolean name="louder" value="false" /><string name="alarm_sound">content://media/1</string><string name="tab">timer</string>"#,
            ),
        );
        write(
            &dp,
            "plenty_clock_snooze.xml",
            &xml(&format!(
                r#"<long name="dev_aaaaaaaa.a2" value="{}" /><int name="n_dev_aaaaaaaa.a2" value="2" /><long name="old" value="5" />"#,
                now + 300_000
            )),
        );
        write(
            &dp,
            "plenty_clock_timers.xml",
            &xml(&format!(
                r#"<string name="list">[{{&quot;id&quot;:&quot;x&quot;,&quot;label&quot;:&quot;Pasta&quot;,&quot;total&quot;:600000,&quot;endsAt&quot;:{},&quot;left&quot;:600000,&quot;running&quot;:true,&quot;repeat&quot;:false,&quot;sound&quot;:&quot;&quot;,&quot;rounds&quot;:0}}]</string>"#,
                now + 400_000
            )),
        );
        // started 1 minute (of time since start-up) ago, 5 s before that
        write(
            &dp,
            "plenty_clock_stopwatch.xml",
            &xml(
                r#"<long name="started" value="940000" /><long name="before" value="5000" /><string name="laps">1000,3000</string>"#,
            ),
        );
        write(
            &dp,
            "plenty_clock_locked.xml",
            &xml(
                r#"<set name="rang_off"><string>dev_aaaaaaaa.a9</string></set><int name="bar" value="-12891561" />"#,
            ),
        );
        write(
            &dp,
            "plenty_clock_awake.xml",
            &xml(r#"<int name="n_dev_aaaaaaaa.a1" value="1" />"#),
        );
        let up = app.join("shared_prefs");
        write(
            &up,
            "plenty_connect.xml",
            &xml(
                r#"<string name="server">srv_1</string><string name="device">dev_aaaaaaaa</string><string name="house">Home</string>"#,
            ),
        );
        write(
            &up,
            "plenty_connect_pull.xml",
            &xml(r#"<long name="clock" value="77" />"#),
        );
        write(
            &up,
            "plenty_connect_app.xml",
            &xml(r#"<int name="sync_minutes" value="60" /><long name="last_sync" value="99" />"#),
        );
        write(
            &up,
            "plenty_clock_sync.xml",
            &xml(
                r#"<string name="own">dev_aaaaaaaa.s1</string><long name="applied" value="5" /><string name="sent">{"snooze":7}</string>"#,
            ),
        );
        write(
            &up,
            "Prefs.xml",
            &xml(r#"<int name="plenty_theme_mode" value="2" />"#),
        );
        let mut phone = Fake::new();
        phone.now.set(now);
        phone.device = Some(dev.join("files"));
        phone.boot = 1_000_000;
        (root, phone, files)
    }

    #[test]
    fn everything_comes_across_once() {
        let now = 1_800_000_000_000;
        let (_root, phone, files) = old_phone(now);
        let store = Store::open(&files).unwrap();
        let t = run(&phone, &store, &files).unwrap();
        assert_eq!(t.records, 7);
        assert_eq!(t.binned, 2);
        assert_eq!(t.timers, 1);
        assert_eq!(t.snoozes, 1);
        assert!(t.joined);
        assert_eq!(t.shared.get("plenty_theme_mode"), Some(&Value::from(2)));
        // ids, revs and unknown fields kept
        let a1 = store.get(COLLECTION, "dev_aaaaaaaa.a1").unwrap().unwrap();
        assert_eq!(a1.rev, 12);
        assert_eq!(a1.data["futureField"], 7);
        assert_eq!(a1.data["label"], "Work");
        // waiting things still wait: the dirty alarm and timer, and the city's delete
        let mut waiting: Vec<(String, bool)> =
            plenty_model::source::SyncSource::pending(&store, COLLECTION)
                .unwrap()
                .into_iter()
                .map(|p| (p.change.id, p.change.deleted))
                .collect();
        waiting.sort();
        assert_eq!(
            waiting,
            vec![
                ("dev_aaaaaaaa.a2".to_string(), false),
                ("dev_aaaaaaaa.c1".to_string(), true),
                ("t1".to_string(), false)
            ]
        );
        // the bin: the city (its delete still waiting) and the old alarm, with their times
        let bin: Vec<(String, Option<i64>)> = store
            .bin(COLLECTION)
            .unwrap()
            .into_iter()
            .map(|s| (s.id, s.deleted_at))
            .collect();
        assert_eq!(
            bin,
            vec![
                ("old1".to_string(), Some(2000)),
                ("dev_aaaaaaaa.c1".to_string(), Some(1000))
            ]
        );
        // settings, this phone's own included
        let s = crate::keep::load_settings(&phone);
        assert_eq!(s.int("snooze"), 7);
        assert!(!s.bool("louder"));
        assert_eq!(s.text("alarm_sound"), "content://media/1");
        // state
        let st = crate::keep::load_state(&phone);
        assert!(st.first_done && st.asked && st.presets_made);
        assert_eq!(
            st.snoozes.get("dev_aaaaaaaa.a2"),
            Some(&Snooze {
                until: now + 300_000,
                done: 2
            })
        );
        assert!(!st.snoozes.contains_key("old"));
        assert!(st.rang_off.contains("dev_aaaaaaaa.a9"));
        assert_eq!(st.bar, 0x3B4A57);
        assert_eq!(st.awake_count.get("dev_aaaaaaaa.a1"), Some(&1));
        // the running timer and the stopwatch (60 s running, 5 s before)
        assert_eq!(crate::timers::load(&phone).len(), 1);
        let sw = crate::timers::stopwatch(&phone);
        assert_eq!(sw.started, now - 60_000);
        assert_eq!(sw.elapsed(now), 65_000);
        assert_eq!(sw.laps, vec![1000, 3000]);
        // Plenty Connect, with no rejoin
        let get = |k: &str| Ledger::get(&store, k).unwrap();
        assert_eq!(get("connect.device").as_deref(), Some("dev_aaaaaaaa"));
        assert_eq!(get(keys::PULL).as_deref(), Some("77"));
        assert_eq!(get(keys::MINUTES).as_deref(), Some("60"));
        assert_eq!(get(keys::OWN).as_deref(), Some("dev_aaaaaaaa.s1"));
        assert_eq!(get(keys::SENT).as_deref(), Some(r#"{"snooze":7}"#));
        // the old files are left where they are, and it's never done again
        assert!(files.join("clock.json").exists());
        assert!(run(&phone, &store, &files).is_none());
    }

    #[test]
    fn opening_takes_over_and_plans_from_it() {
        let now = 1_800_000_000_000;
        let (_root, phone, files) = old_phone(now);
        let mut c = crate::keep::Clock::open(&phone, Some(&files));
        assert_eq!(c.alarms().len(), 2);
        assert_eq!(c.group("dev_aaaaaaaa.g1").map(|g| g.on), Some(false));
        crate::plan::replan(&phone, &mut c);
        let planned = phone.last_plan();
        // the work alarm is in a group that is off; the one-off rings
        assert!(!planned.iter().any(|r| r.id == "dev_aaaaaaaa.a1"));
        assert!(planned.iter().any(|r| r.id == "dev_aaaaaaaa.a2"));
        // the snooze still rings
        assert!(planned.iter().any(|r| r.id == "dev_aaaaaaaa.a2#snooze"));
    }

    #[test]
    fn a_new_install_has_nothing_to_take() {
        let root = tempfile::tempdir().unwrap();
        let files = root.path().join("app").join("files");
        std::fs::create_dir_all(&files).unwrap();
        let phone = Fake::new();
        let store = Store::open(&files).unwrap();
        assert!(run(&phone, &store, &files).is_none());
        assert!(!needed(&store));
    }

    #[test]
    fn damaged_files_are_left_out_not_a_crash() {
        let root = tempfile::tempdir().unwrap();
        let app = root.path().join("app");
        let files = app.join("files");
        write(&files, "clock.json", "{not json");
        write(&files, "plenty_recycle_bin.json", "[{]");
        write(
            &app.join("shared_prefs"),
            "plenty_clock.xml",
            "<map><int name=",
        );
        let phone = Fake::new();
        let store = Store::open(&files).unwrap();
        let t = run(&phone, &store, &files).unwrap();
        assert_eq!(t.records, 0);
        assert_eq!(t.settings, 0);
    }
}
