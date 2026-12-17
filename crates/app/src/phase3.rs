//! Phase 3's screens and pages: Plenty Connect (the page, joining by QR code or link, Welcome back and Use Plenty
//! Connect?, Sync now, syncing in the background and a few seconds after a change, Disconnect and Leave), Your data
//! (Choose what to export and import, Transfer between devices, What's stored), Backups, Export the bin, Share with
//! someone, and Settings › Home Assistant. The rules are in Clock's logic (`clock_logic::{sync, yours, ha}`); this
//! is the glue to the phone and the screen.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use clock::record::{Item, Record};
use clock_logic::keep::Clock;
use clock_logic::phone::Phone;
use clock_logic::{fill, sync, w, yours};
use plenty_sync::link::JoinLink;
use plenty_sync::Client;
use plenty_ui::settings::{self, ids, Page, SyncNow, Value};
use plenty_ui::words::word;
use serde_json::{json, Value as Json};
use slint::{ComponentHandle, Model, ModelRc, VecModel};

use crate::{
    apply_theme, confirm, now_ms, say, show_settings, show_tab, AppPhone, ClockWindow, PickItem,
    St, ACCENT, BAR, P3G,
};

/// The backup settings' names in the app's own file.
pub(crate) mod backup_keys {
    /// The folder's address.
    pub const TREE: &str = "backup_tree";
    /// OFF, DAILY or WEEKLY.
    pub const EVERY: &str = "backup_every";
    /// When the last one was made.
    pub const LAST: &str = "backup_last";
    /// Its problem.
    pub const PROBLEM: &str = "backup_problem";
    /// How many to keep.
    pub const KEEP: &str = "backup_keep";
    /// A copy goes to Plenty Connect.
    pub const TO_CONNECT: &str = "backup_to_connect";
}

/// The scheduled backup's job.
pub(crate) const BACKUP_JOB: &str = "backup";

/// What the tick boxes are for.
#[derive(Debug, Clone)]
enum Pick {
    Export,
    Import(yours::Opened),
    Share,
}

/// Phase 3's own state.
#[derive(Default)]
pub(crate) struct P3 {
    client: Option<Arc<Client>>,
    sync_now: Option<SyncNow>,
    link: Option<JoinLink>,
    pick: Option<Pick>,
    picks: Vec<(String, bool)>,
    /// What the new password is for: `backup` (the backup password), `export`, `move_save`, `move_share`.
    pw_for: Option<String>,
    /// The parts ticked, waiting for a password.
    export_parts: Vec<String>,
    /// A locked file waiting for its password, and what it's for (`import` or `move`).
    locked: Option<(Vec<u8>, String)>,
    /// Another Plenty app here that's joined (asked once a run).
    here: Option<Option<(String, plenty_sync::family::Status)>>,
    welcome_asked: bool,
    /// Home Assistant's things to choose from.
    ha_entities: Vec<(String, String)>,
    /// What the Send once dialog's "another way" shares.
    pub(crate) share_words: Option<(String, String)>,
}

/// The state and the phone, for work that finishes later on the screen's thread.
type Ctx = (Rc<RefCell<St>>, Rc<dyn AppPhone>);

thread_local! {
    static CTX: RefCell<Option<Ctx>> = const { RefCell::new(None) };
}

/// Runs `f` on the screen's thread with the window, the state and the phone (after background work).
pub(crate) fn later(
    w: slint::Weak<ClockWindow>,
    f: impl FnOnce(&ClockWindow, &Rc<RefCell<St>>, &dyn AppPhone) + Send + 'static,
) {
    let _ = slint::invoke_from_event_loop(move || {
        let Some(win) = w.upgrade() else { return };
        let ctx = CTX.with(|c| c.borrow().clone());
        if let Some((st, phone)) = ctx {
            f(&win, &st, phone.as_ref());
        }
    });
}

/// Runs `f` a moment from now on the screen's thread (when the state that's borrowed now is free again).
pub(crate) fn soon(
    win: &ClockWindow,
    f: impl FnOnce(&ClockWindow, &Rc<RefCell<St>>, &dyn AppPhone) + 'static,
) {
    let wk = win.as_weak();
    slint::Timer::single_shot(std::time::Duration::from_millis(1), move || {
        let Some(win) = wk.upgrade() else { return };
        let ctx = CTX.with(|c| c.borrow().clone());
        if let Some((st, phone)) = ctx {
            f(&win, &st, phone.as_ref());
        }
    });
}

/// A phone that only reads and writes Clock's device files (for the sync's background thread).
pub(crate) struct DeviceOnly {
    pub(crate) dir: Option<PathBuf>,
}

impl Phone for DeviceOnly {
    fn now(&self) -> i64 {
        now_ms()
    }
    fn zone(&self) -> String {
        jiff::tz::TimeZone::system()
            .iana_name()
            .unwrap_or("UTC")
            .to_string()
    }
    fn plan(&self, _rings: &[plenty_shell::alarm::Ring]) -> Result<(), String> {
        Err("not here".into())
    }
    fn device_read(&self, name: &str) -> Option<Vec<u8>> {
        std::fs::read(self.dir.as_ref()?.join(name)).ok()
    }
    fn device_write(&self, name: &str, bytes: &[u8]) -> Result<(), String> {
        let dir = self.dir.as_ref().ok_or("no device storage")?;
        let to = dir.join(name);
        let tmp = dir.join(format!("{name}.plenty-new"));
        std::fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &to).map_err(|e| e.to_string())
    }
}

/// Starts phase 3: remembers the state for background work, and schedules syncing and backups.
pub(crate) fn start(win: &ClockWindow, st: &Rc<RefCell<St>>, phone: Rc<dyn AppPhone>) {
    CTX.with(|c| *c.borrow_mut() = Some((st.clone(), phone.clone())));
    let s = st.borrow_mut();
    if let Some(store) = s.clock.store() {
        if joined(&store) {
            phone.run_every(sync::JOB_EVERY, sync::minutes(&store));
        }
    }
    if s.saved.own.contains_key(backup_keys::TREE)
        || s.saved.own.contains_key(backup_keys::TO_CONNECT)
    {
        phone.run_every(BACKUP_JOB, 24 * 60);
    }
    // Sync with another device and through a folder: the next round at the next whole interval
    if let (Some(keep), Some(store)) = (phone.sync_keep(), s.clock.store()) {
        crate::othersync::schedule(phone.as_ref(), &keep, sync::minutes(&store));
    }
    words(win);
    drop(s);
    wire(win, st, phone);
}

fn joined(store: &plenty_store::Store) -> bool {
    plenty_model::source::Ledger::get(store, "connect.device")
        .ok()
        .flatten()
        .is_some()
}

fn client(s: &mut St, phone: &dyn AppPhone) -> Option<Arc<Client>> {
    if let Some(c) = &s.p3.client {
        return Some(c.clone());
    }
    let c = Arc::new(phone.client(s.clock.store()?)?);
    s.p3.client = Some(c.clone());
    Some(c)
}

fn words(win: &ClockWindow) {
    let g = win.global::<P3G>();
    g.set_pw_pass_label(word("plenty_protect_password").into());
    g.set_pw_again_label(word("plenty_protect_again").into());
    g.set_j_bar(word("plenty_connect").into());
}

// ---------------------------------------------------------------- pages

/// Clock's pages for phase 3, or None.
pub(crate) fn page(st: &St, phone: &dyn AppPhone, id: &str) -> Option<Page> {
    match id {
        ids::CONNECT => Some(connect_page(st, phone)),
        ids::BACKUPS => Some(backups_page(st, phone)),
        clock_logic::pages::ids::HA => Some(clock_logic::pages::home_assistant(
            &st.clock,
            phone.ha_token().is_some(),
        )),
        _ => None,
    }
}

fn connect_page(st: &St, phone: &dyn AppPhone) -> Page {
    let store = st.clock.store();
    let c = st.p3.client.clone();
    let get = |f: &dyn Fn(&Client) -> Option<String>| c.as_deref().and_then(f);
    let joined = c.as_deref().is_some_and(Client::is_joined);
    let welcome = if joined {
        None
    } else {
        st.p3
            .here
            .clone()
            .flatten()
            .map(|(_, s)| (s.person.unwrap_or_default(), s.house.unwrap_or_default()))
    };
    let _ = phone;
    settings::connect(&settings::Connect {
        description: None,
        note: None,
        joined,
        needs_rejoin: c.as_deref().is_some_and(Client::needs_rejoin),
        server: get(&Client::server_name),
        person: get(&Client::person_name),
        device: get(&Client::device_name),
        home: get(&Client::home),
        away: get(&Client::away),
        encrypted: match c.as_deref() {
            Some(c) if c.needs_rejoin() => settings::Encrypted::Rejoin,
            Some(c) if c.is_key_checked() => settings::Encrypted::Yes,
            Some(c) if c.is_encrypted() => settings::Encrypted::Unchecked,
            _ => settings::Encrypted::No,
        },
        last_sync: store.as_deref().map(sync::last).unwrap_or(0),
        now: now_ms(),
        last_problem: store.as_deref().and_then(sync::problem),
        sync_now: st.p3.sync_now.clone().unwrap_or(SyncNow::Idle),
        waiting_for: None,
        every: store.as_deref().map(sync::minutes).unwrap_or(sync::EVERY),
        kinds: store.as_deref().map(sync::kinds).unwrap_or_default(),
        stays_here: clock::settings::stays_on_phone_parts(),
        welcome_back: welcome,
    })
}

fn own(st: &St, k: &str) -> Option<String> {
    st.saved.own.get(k).filter(|v| !v.is_empty()).cloned()
}

fn backup_every(st: &St) -> String {
    own(st, backup_keys::EVERY).unwrap_or_else(|| "DAILY".into())
}

fn backup_keep(st: &St) -> usize {
    plenty_backup::schedule::default_keep(
        plenty_backup::schedule::Every::from_name(&backup_every(st)),
        own(st, backup_keys::KEEP).and_then(|v| v.parse().ok()),
    )
}

/// A picked folder's name, from its address (`…/tree/primary%3ADocuments%2FBackups` is "Backups").
pub(crate) fn folder_name(tree: &str) -> String {
    let id = tree.rsplit('/').next().unwrap_or(tree);
    let id = id
        .replace("%3A", ":")
        .replace("%2F", "/")
        .replace("%20", " ");
    let name = id.rsplit(['/', ':']).find(|s| !s.is_empty()).unwrap_or("");
    if name.is_empty() || name == "primary" {
        "Phone storage".into()
    } else {
        name.to_string()
    }
}

fn backups_page(st: &St, phone: &dyn AppPhone) -> Page {
    let joined = st.clock.store().as_deref().is_some_and(joined);
    settings::backups(&settings::Backups {
        folder: own(st, backup_keys::TREE).map(|t| folder_name(&t)),
        every: backup_every(st),
        password: phone.has_backup_password(),
        joined,
        to_connect: own(st, backup_keys::TO_CONNECT).is_some(),
        last: own(st, backup_keys::LAST)
            .and_then(|v| v.parse().ok())
            .unwrap_or(0),
        now: now_ms(),
        problem: own(st, backup_keys::PROBLEM),
        keep: backup_keep(st),
    })
}

/// A setting on one of phase 3's pages. True when it was one of these.
pub(crate) fn set_value(
    win: &ClockWindow,
    st: &Rc<RefCell<St>>,
    phone: &dyn AppPhone,
    key: &str,
    v: &Value,
) -> bool {
    let mut s = st.borrow_mut();
    let store = s.clock.store();
    if let Some(kind) = key.strip_prefix("plenty_connect_sends:") {
        if let (Some(store), Some(k), Value::Bool(on)) = (store, sync::send_kind(kind), v) {
            sync::set_sends(&store, k, *on);
            if *on {
                phone.run_soon(sync::JOB, 1);
            }
        }
        return true;
    }
    match key {
        "sync_minutes" => {
            if let (Some(store), Value::Int(m)) = (store, v) {
                sync::set_minutes(&store, *m);
                phone.run_every(sync::JOB_EVERY, sync::minutes(&store));
            }
        }
        "every" => {
            if let Value::Text(t) = v {
                s.saved.own.insert(backup_keys::EVERY.into(), t.clone());
                s.keep_saved();
                phone.run_every(BACKUP_JOB, 24 * 60);
            }
        }
        "keep" => {
            if let Value::Int(n) = v {
                s.saved
                    .own
                    .insert(backup_keys::KEEP.into(), (*n).clamp(1, 100).to_string());
                s.keep_saved();
            }
        }
        "to_connect" => {
            if let Value::Bool(on) = v {
                if *on {
                    s.saved
                        .own
                        .insert(backup_keys::TO_CONNECT.into(), "1".into());
                    phone.run_every(BACKUP_JOB, 24 * 60);
                } else {
                    s.saved.own.remove(backup_keys::TO_CONNECT);
                }
                s.keep_saved();
                if *on && !phone.has_backup_password() {
                    say(
                        win,
                        Some(word("plenty_core_backups_connect_info").to_string()),
                    );
                }
            }
        }
        "plenty_backup_password" => {
            if matches!(v, Value::Bool(false)) {
                let _ = phone.set_backup_password(None);
            } else {
                drop(s);
                ask_password(win, st, "backup");
                return true;
            }
        }
        _ => return false,
    }
    drop(s);
    show_settings(win, &st.borrow(), phone);
    true
}

// ---------------------------------------------------------------- actions

/// An action on one of phase 3's pages. True when it was one of these.
pub(crate) fn action(
    win: &ClockWindow,
    st: &Rc<RefCell<St>>,
    phone: &dyn AppPhone,
    id: &str,
) -> bool {
    match id {
        "sync_now" => sync_now(win, st, phone),
        "leave" => {
            let mut s = st.borrow_mut();
            let house = server_name(&s);
            let title = w("plenty_connect_leave");
            let body = fill("plenty_connect_leave_one_confirm", &[&house]);
            confirm(
                win,
                &mut s,
                "leave",
                &title,
                &body,
                &title,
                &w("cancel"),
                true,
            );
        }
        "leave_all" => {
            let mut s = st.borrow_mut();
            let house = server_name(&s);
            let options = vec![
                ("keep".to_string(), w("plenty_connect_leave_keep")),
                ("delete".to_string(), w("plenty_connect_leave_delete")),
            ];
            crate::choose(
                win,
                &mut s,
                "leave_all",
                &fill("plenty_connect_leave_all_title", &[&house]),
                options,
                "keep",
            );
        }
        "scan" => {
            let wk = win.as_weak();
            phone.scan_code(
                word("plenty_connect_scan"),
                Box::new(move |code| {
                    let Some(code) = code else { return };
                    later(wk, move |win, st, phone| got_link(win, st, phone, &code));
                }),
            );
        }
        "paste" => {
            let mut s = st.borrow_mut();
            // the clipboard only when it holds a join link
            let now = phone
                .paste()
                .filter(|t| JoinLink::parse(t.trim()).is_some())
                .unwrap_or_default();
            crate::ask_text(
                win,
                &mut s,
                "join_link",
                &w("plenty_connect_paste"),
                &w("plenty_connect_paste"),
                "plentyconnect:…",
                &now,
            );
        }
        "connect_this" => connect_through_family(win, st, phone),
        "choose_export" => {
            let parts = yours::parts();
            let picks: Vec<(String, bool)> = parts
                .iter()
                .map(|p| (p.clone(), p != plenty_backup::everything::CONNECT))
                .collect();
            show_pick(
                win,
                st,
                Pick::Export,
                picks,
                &w("plenty_data_choose_export"),
                &w("plenty_pick_export_intro"),
                &w("plenty_everything_export"),
            );
        }
        "choose_import" => {
            let wk = win.as_weak();
            phone.open_file(Box::new(move |bytes| {
                let Some(bytes) = bytes else { return };
                later(wk, move |win, st, phone| {
                    file_in(win, st, phone, bytes, "import")
                });
            }));
        }
        "move_from_file" => {
            let wk = win.as_weak();
            phone.open_file(Box::new(move |bytes| {
                let Some(bytes) = bytes else { return };
                later(wk, move |win, st, phone| {
                    file_in(win, st, phone, bytes, "move")
                });
            }));
        }
        "move_save" | "move_share" => ask_password(win, st, id),
        "move_nearby" => move_nearby(win, st, phone),
        "move_scan" => move_scan(win, phone),
        "whats_stored" => {
            let mut s = st.borrow_mut();
            let bin = s.clock.bin(phone).len();
            let text = yours::whats_stored(&s.clock.records, bin);
            confirm(
                win,
                &mut s,
                "nothing",
                &w("plenty_whats_stored"),
                &text,
                "OK",
                &w("cancel"),
                false,
            );
        }
        "backup_folder" => {
            let wk = win.as_weak();
            phone.pick_folder(Box::new(move |tree| {
                let Some(tree) = tree else { return };
                later(wk, move |win, st, phone| {
                    let mut s = st.borrow_mut();
                    s.saved.own.insert(backup_keys::TREE.into(), tree);
                    s.saved.own.remove(backup_keys::PROBLEM);
                    s.keep_saved();
                    phone.run_every(BACKUP_JOB, 24 * 60);
                    show_settings(win, &s, phone);
                });
            }));
        }
        "backup_now" => {
            let said = {
                let mut s = st.borrow_mut();
                backup_now(&mut s, phone, true)
            };
            say(win, Some(said));
            show_settings(win, &st.borrow(), phone);
        }
        "clk_ha_address" => {
            let mut s = st.borrow_mut();
            let now = s.clock.settings.text("ha_address");
            crate::ask_text(
                win,
                &mut s,
                "ha_address",
                &w("clk_ha_address"),
                &w("clk_ha_address"),
                "http://homeassistant.local:8123",
                &now,
            );
        }
        "clk_ha_token" => {
            let mut s = st.borrow_mut();
            crate::ask_text(
                win,
                &mut s,
                "ha_token",
                &w("clk_ha_token"),
                &w("clk_ha_token"),
                &w("clk_ha_token_hint"),
                "",
            );
        }
        "clk_ha_test" => ha_entities(win, st, phone, false),
        "clk_ha_lights" => ha_entities(win, st, phone, true),
        _ => return false,
    }
    true
}

/// A confirm dialog's main button. True when it was one of these.
pub(crate) fn confirmed(
    win: &ClockWindow,
    st: &Rc<RefCell<St>>,
    phone: &dyn AppPhone,
    then: &str,
) -> bool {
    match then {
        "nothing" => {}
        "leave" => leave(win, st, phone, None),
        "leave_delete" => leave(win, st, phone, Some(true)),
        "welcome_yes" => connect_through_family(win, st, phone),
        "welcome_no" => {
            let mut s = st.borrow_mut();
            if let Some(store) = s.clock.store() {
                let _ =
                    plenty_model::source::Ledger::put(store.as_ref(), "clock.welcome_never", "1");
            }
            s.p3.welcome_asked = true;
        }
        _ => return false,
    }
    true
}

/// A line typed in the text dialog. True when it was one of these.
pub(crate) fn text_done(
    win: &ClockWindow,
    st: &Rc<RefCell<St>>,
    phone: &dyn AppPhone,
    what: &str,
    text: &str,
) -> bool {
    match what {
        "join_link" => got_link(win, st, phone, text),
        "ha_address" => {
            let mut s = st.borrow_mut();
            let t = text.trim().trim_end_matches('/').to_string();
            let _ = s.clock.settings.set("ha_address", &json!(t));
            s.clock.save_settings(phone);
            show_settings(win, &s, phone);
        }
        "ha_token" => {
            let t = text.trim();
            let r = phone.set_ha_token(if t.is_empty() { None } else { Some(t) });
            say(
                win,
                Some(match r {
                    Ok(()) => w("clk_ha_token_saved"),
                    Err(e) => e,
                }),
            );
            show_settings(win, &st.borrow(), phone);
        }
        _ => return false,
    }
    true
}

/// A choice made in the choice dialog for phase 3. True when it was one of these.
pub(crate) fn chose(
    win: &ClockWindow,
    st: &mut St,
    phone: &dyn AppPhone,
    what: &str,
    v: &str,
) -> bool {
    if what == "leave_all" {
        if v == "delete" {
            let house = server_name(st);
            confirm(
                win,
                st,
                "leave_delete",
                &w("plenty_connect_leave_sure_title"),
                &fill("plenty_connect_leave_sure", &[&house]),
                &w("plenty_connect_leave_delete"),
                &w("cancel"),
                true,
            );
        } else {
            let _ = phone;
            soon(win, |win, st, phone| leave(win, st, phone, Some(false)));
        }
        return true;
    }
    if what != "ha_lights" {
        return false;
    }
    let mut now = clock_logic::ha::lights(&st.clock.settings);
    if now.iter().any(|e| e == v) {
        now.retain(|e| e != v);
    } else if now.len() < 20 {
        now.push(v.to_string());
    }
    let _ = st.clock.settings.set("ha_lights", &json!(now.join(",")));
    st.clock.save_settings(phone);
    clock_logic::plan::replan(phone, &mut st.clock);
    show_settings(win, st, phone);
    true
}

// ---------------------------------------------------------------- Plenty Connect

fn server_name(s: &St) -> String {
    s.p3.client
        .as_deref()
        .and_then(Client::server_name)
        .unwrap_or_else(|| w("plenty_connect"))
}

/// Disconnects this app (`None`), or leaves the server keeping or deleting your data there.
fn leave(win: &ClockWindow, st: &Rc<RefCell<St>>, phone: &dyn AppPhone, server: Option<bool>) {
    let c = client(&mut st.borrow_mut(), phone);
    let store = st.borrow().clock.store();
    let wk = win.as_weak();
    std::thread::spawn(move || {
        let r = match (&c, server) {
            (Some(c), None) => c.leave(false).map_err(|e| e.message),
            (Some(c), Some(delete)) => c.leave_server(delete).map(|_| ()).map_err(|e| e.message),
            (None, _) => Ok(()),
        };
        if r.is_ok() {
            if let Some(store) = &store {
                sync::forget_server(store);
            }
        }
        later(wk, move |win, st, phone| {
            let mut s = st.borrow_mut();
            s.p3.sync_now = None;
            let said = match (&r, server) {
                (Err(e), _) => fill("plenty_connect_leave_failed", &[e]),
                (Ok(()), None) => w("clk_disconnected"),
                (Ok(()), Some(true)) => w("plenty_connect_left_delete"),
                (Ok(()), Some(false)) => w("plenty_connect_left_keep"),
            };
            s.clock.reload(phone);
            s.clock.prefix = None;
            say(win, Some(said));
            show_settings(win, &s, phone);
        });
    });
}

fn sync_now(win: &ClockWindow, st: &Rc<RefCell<St>>, phone: &dyn AppPhone) {
    let mut s = st.borrow_mut();
    let (Some(c), Some(store)) = (client(&mut s, phone), s.clock.store()) else {
        return;
    };
    if s.p3.sync_now == Some(SyncNow::Syncing) {
        return;
    }
    s.p3.sync_now = Some(SyncNow::Syncing);
    show_settings(win, &s, phone);
    let dev = phone.device_dir();
    let wk = win.as_weak();
    std::thread::spawn(move || {
        let out = sync::sync_once(&DeviceOnly { dir: dev }, &c, &store);
        later(wk, move |win, st, phone| {
            let mut s = st.borrow_mut();
            s.p3.sync_now = Some(match &out.problem {
                None => SyncNow::Synced,
                Some(p) => SyncNow::Failed(p.clone()),
            });
            after_sync(win, &mut s, phone);
        });
    });
}

/// After a sync or a join: everything read again, every alarm planned, the screen drawn again.
fn after_sync(win: &ClockWindow, s: &mut St, phone: &dyn AppPhone) {
    s.clock.reload(phone);
    s.clock.prefix = s.p3.client.as_ref().and_then(|c| c.prefix());
    clock_logic::plan::replan(phone, &mut s.clock);
    if win.get_screen() == 1 {
        show_settings(win, s, phone);
    } else if win.get_screen() == 0 {
        show_tab(win, s, phone);
    }
}

fn got_link(win: &ClockWindow, st: &Rc<RefCell<St>>, phone: &dyn AppPhone, text: &str) {
    let Some(link) = JoinLink::parse(text.trim()) else {
        say(win, Some(word("plenty_connect_bad_link").to_string()));
        return;
    };
    let mut s = st.borrow_mut();
    s.p3.link = Some(link.clone());
    show_join(win, &link, None, &plenty_ui::join::State::Checking);
    win.set_screen(14);
    let Some(c) = client(&mut s, phone) else {
        return;
    };
    let wk = win.as_weak();
    std::thread::spawn(move || {
        let preview = c.preview(&link).ok().flatten();
        later(wk, move |win, _st, _phone| {
            let person = preview.as_ref().and_then(|v| v.person.clone());
            show_join(
                win,
                &link,
                person.as_deref(),
                &plenty_ui::join::State::Ready {
                    house: preview.map(|v| v.house),
                },
            );
        });
    });
}

fn show_join(
    win: &ClockWindow,
    link: &JoinLink,
    person: Option<&str>,
    state: &plenty_ui::join::State,
) {
    let v = plenty_ui::join::view(
        link.home.as_deref(),
        link.away.as_deref(),
        link.fingerprint.is_some(),
        person,
        state,
    );
    let g = win.global::<P3G>();
    g.set_j_title(v.title.into());
    g.set_j_house(v.house.into());
    g.set_j_text(v.text.into());
    g.set_j_home_label(v.home.0.into());
    g.set_j_home(v.home.1.into());
    g.set_j_away_label(v.away.0.into());
    g.set_j_away(v.away.1.into());
    g.set_j_checked(v.checked_line.into());
    g.set_j_hint(v.name_hint.into());
    g.set_j_note(v.name_note.into());
    g.set_j_locked(v.locked_name.is_some());
    if let Some(n) = v.locked_name {
        g.set_j_name(n.into());
    }
    g.set_j_show_name(v.show_name);
    g.set_j_button(v.button.into());
    g.set_j_enabled(v.enabled);
    g.set_j_busy(matches!(
        state,
        plenty_ui::join::State::Joining | plenty_ui::join::State::Checking
    ));
    g.set_j_status(v.status.into());
}

fn join_pressed(win: &ClockWindow, st: &Rc<RefCell<St>>, phone: &dyn AppPhone) {
    let g = win.global::<P3G>();
    if g.get_j_button() == word("plenty_got_it") {
        win.set_screen(1);
        show_settings(win, &st.borrow(), phone);
        return;
    }
    let mut s = st.borrow_mut();
    let Some(link) = s.p3.link.clone() else {
        return;
    };
    let Some(c) = client(&mut s, phone) else {
        return;
    };
    let Some(store) = s.clock.store() else { return };
    let name = g.get_j_name().to_string();
    let person = if g.get_j_locked() {
        Some(name.clone())
    } else {
        None
    };
    show_join(
        win,
        &link,
        person.as_deref(),
        &plenty_ui::join::State::Joining,
    );
    let device = phone.device_name();
    let dev = phone.device_dir();
    let wk = win.as_weak();
    std::thread::spawn(move || {
        let given = if person.is_some() || name.trim().is_empty() {
            None
        } else {
            Some(name.trim().to_string())
        };
        let result = c
            .join(&link, &device, given.as_deref())
            .and_then(|_| c.hello())
            .map(|_| sync::sync_once(&DeviceOnly { dir: dev }, &c, &store));
        let house = c.server_name().unwrap_or_default();
        later(wk, move |win, st, phone| {
            let state = match result {
                Ok(_) => plenty_ui::join::State::Joined { house },
                Err(e) => plenty_ui::join::State::Failed(e.message),
            };
            let mut s = st.borrow_mut();
            if matches!(state, plenty_ui::join::State::Joined { .. }) {
                if let Some(store) = s.clock.store() {
                    phone.run_every(sync::JOB_EVERY, sync::minutes(&store));
                }
                after_sync(win, &mut s, phone);
            }
            show_join(win, &link, person.as_deref(), &state);
        });
    });
}

/// Joins through another Plenty app here (Welcome back, Use Plenty Connect?): its one-time code, no QR code.
fn connect_through_family(win: &ClockWindow, st: &Rc<RefCell<St>>, phone: &dyn AppPhone) {
    let mut s = st.borrow_mut();
    let Some((pkg, status)) = s.p3.here.clone().flatten().or_else(|| phone.joined_here()) else {
        say(win, Some(word("plenty_connect_failed").to_string()));
        return;
    };
    let link = match phone.family_code(&pkg) {
        Ok(l) => l,
        Err(e) => {
            say(win, Some(e));
            return;
        }
    };
    let (Some(c), Some(store)) = (client(&mut s, phone), s.clock.store()) else {
        return;
    };
    say(
        win,
        Some(plenty_ui::join::welcome_back_said(
            status.house.as_deref(),
            None,
        )),
    );
    let device = phone.device_name();
    let dev = phone.device_dir();
    let house = status.house.clone();
    let wk = win.as_weak();
    std::thread::spawn(move || {
        let result = c
            .join(&link, &device, None)
            .and_then(|_| c.hello())
            .map(|_| sync::sync_once(&DeviceOnly { dir: dev }, &c, &store))
            .map(|_| ())
            .map_err(|e| e.message);
        later(wk, move |win, st, phone| {
            let mut s = st.borrow_mut();
            let ok = result.is_ok();
            say(
                win,
                Some(plenty_ui::join::welcome_back_said(
                    house.as_deref(),
                    Some(result),
                )),
            );
            if ok {
                if let Some(store) = s.clock.store() {
                    phone.run_every(sync::JOB_EVERY, sync::minutes(&store));
                }
                // first open: alarms are set straight away, before the screen closes
                if win.get_screen() == 2 {
                    s.clock.state.first_done = true;
                    s.clock.save_state(phone);
                    win.set_screen(0);
                }
                after_sync(win, &mut s, phone);
            }
        });
    });
}

/// First open: "Use Plenty Connect?" instead of the one screen, when another Plenty app here is joined.
pub(crate) fn first_open(win: &ClockWindow, st: &Rc<RefCell<St>>, phone: &dyn AppPhone) {
    let here = phone.joined_here();
    st.borrow_mut().p3.here = Some(here.clone());
    let Some((pkg, status)) = here else { return };
    let app = phone
        .app_label(&pkg)
        .unwrap_or_else(|| "Plenty Connect".into());
    let syncs: Vec<String> = clock::sync::SendKind::ALL
        .iter()
        .map(|k| k.words())
        .collect();
    let fo = plenty_ui::first_open::use_connect(
        &plenty_ui::first_open::JoinedHere {
            app,
            house: status.house.clone().unwrap_or_default(),
            person: status.person.clone(),
        },
        &w("app_home_name"),
        &syncs,
    );
    win.set_fo_title(fo.title.into());
    win.set_fo_body(fo.body.into());
    win.set_fo_tagline(fo.tagline.into());
    win.set_fo_main(fo.main.into());
    win.set_fo_second(fo.second.into());
    win.set_fo_third("".into());
    win.set_fo_link("".into());
    win.set_fo_card_title(fo.card_title.into());
    win.set_fo_card_lines(crate::strings(fo.card_lines));
    win.set_fo_connect(true);
}

/// "No, set it up another way": back to the one screen.
pub(crate) fn first_open_plain(win: &ClockWindow) {
    let fo = plenty_ui::first_open::one_screen_join(&w("app_name"), &w("clk_promise"));
    win.set_fo_title(fo.title.into());
    win.set_fo_body(fo.body.into());
    win.set_fo_tagline("".into());
    win.set_fo_main(fo.main.into());
    win.set_fo_second(fo.second.into());
    win.set_fo_third(fo.third.into());
    win.set_fo_link(fo.link.into());
    win.set_fo_card_title("".into());
    win.set_fo_card_lines(crate::strings(vec![]));
    win.set_fo_connect(false);
}

/// "Use Plenty Connect?"'s Yes.
pub(crate) fn first_open_yes(win: &ClockWindow, st: &Rc<RefCell<St>>, phone: &dyn AppPhone) {
    say(
        win,
        Some(fill(
            "clk_getting_things",
            &[&st
                .borrow()
                .p3
                .here
                .clone()
                .flatten()
                .and_then(|(_, s)| s.house)
                .unwrap_or_default()],
        )),
    );
    connect_through_family(win, st, phone);
}

/// Welcome back, once a run on the Alarms tab, when another Plenty app here is joined and this one isn't.
pub(crate) fn maybe_welcome(win: &ClockWindow, st: &Rc<RefCell<St>>, phone: &dyn AppPhone) {
    let mut s = st.borrow_mut();
    let Some(store) = s.clock.store() else { return };
    let never = plenty_model::source::Ledger::get(store.as_ref(), "clock.welcome_never")
        .ok()
        .flatten()
        .is_some();
    if !plenty_sync::family::ask_welcome_back(
        s.p3.welcome_asked,
        never,
        win.get_screen() == 0,
        s.clock.state.first_done,
        joined(&store),
    ) {
        return;
    }
    s.p3.welcome_asked = true;
    let here = phone.joined_here();
    s.p3.here = Some(here.clone());
    let Some((_, status)) = here else { return };
    let (title, body, yes, no) =
        plenty_ui::join::welcome_back(status.person.as_deref(), status.house.as_deref());
    confirm(win, &mut s, "welcome_yes", &title, &body, &yes, &no, false);
}

/// The Plenty Connect page's details are read from the client: made when Settings opens.
pub(crate) fn opening_settings(st: &Rc<RefCell<St>>, phone: &dyn AppPhone) {
    let mut s = st.borrow_mut();
    let _ = client(&mut s, phone);
    if s.p3.here.is_none() {
        let joined = s.p3.client.as_deref().is_some_and(Client::is_joined);
        s.p3.here = Some(if joined { None } else { phone.joined_here() });
    }
}

// ---------------------------------------------------------------- Your data

#[allow(clippy::too_many_arguments)]
fn show_pick(
    win: &ClockWindow,
    st: &Rc<RefCell<St>>,
    pick: Pick,
    picks: Vec<(String, bool)>,
    title: &str,
    intro: &str,
    main: &str,
) {
    let g = win.global::<P3G>();
    g.set_pick_title(title.into());
    g.set_pick_intro(intro.into());
    g.set_pick_main(main.into());
    let items: Vec<PickItem> = picks
        .iter()
        .map(|(id, on)| PickItem {
            label: pick_words(&pick, id).into(),
            line: if id == plenty_backup::everything::CONNECT {
                w("clk_connect_locked").into()
            } else {
                "".into()
            },
            on: *on,
        })
        .collect();
    g.set_picks(ModelRc::new(VecModel::from(items)));
    let mut s = st.borrow_mut();
    s.p3.pick = Some(pick);
    s.p3.picks = picks;
    win.set_dialog(30);
}

fn pick_words(pick: &Pick, id: &str) -> String {
    match pick {
        Pick::Share => id
            .split_once('|')
            .map(|(_, t)| t.to_string())
            .unwrap_or_default(),
        _ => yours::part_words(id),
    }
}

fn ticked(st: &St) -> Vec<String> {
    st.p3
        .picks
        .iter()
        .filter(|(_, on)| *on)
        .map(|(id, _)| id.clone())
        .collect()
}

fn pick_done(win: &ClockWindow, st: &Rc<RefCell<St>>, phone: &dyn AppPhone) {
    let (pick, parts) = {
        let s = st.borrow();
        (s.p3.pick.clone(), ticked(&s))
    };
    match pick {
        Some(Pick::Export) => {
            if parts.is_empty() {
                return;
            }
            st.borrow_mut().p3.export_parts = parts.clone();
            if parts
                .iter()
                .any(|p| p == plenty_backup::everything::CONNECT)
            {
                // Plenty Connect details only ever go locked
                ask_password(win, st, "export");
            } else {
                export(win, st, phone, &parts, None, false);
            }
        }
        Some(Pick::Import(opened)) => bring_in(win, st, phone, &opened, &parts),
        Some(Pick::Share) => {
            let ids: Vec<String> = parts
                .iter()
                .filter_map(|p| p.split_once('|').map(|(id, _)| id.to_string()))
                .collect();
            share(win, st, phone, &ids);
        }
        None => {}
    }
}

fn export_from<'a>(
    s: &'a St,
    connect: Option<Json>,
    prefs: &'a serde_json::Map<String, Json>,
) -> yours::ExportFrom<'a> {
    let now = now_ms();
    let tz = jiff::tz::TimeZone::system();
    let local = jiff::Timestamp::from_millisecond(now)
        .map(|t| t.to_zoned(tz).datetime())
        .unwrap_or_default();
    yours::ExportFrom {
        records: &s.clock.records,
        settings: &s.clock.settings,
        prefs,
        connect,
        local,
        now,
        version: env!("CARGO_PKG_VERSION"),
        bin: s.clock.bin_at(now),
    }
}

fn connect_json(s: &St) -> Option<Json> {
    connect_json_of(s.p3.client.as_deref()?, s.clock.store()?.as_ref())
}

/// `connect.json`'s details (no keys or secrets: those never leave the phone).
pub(crate) fn connect_json_of(c: &Client, store: &plenty_store::Store) -> Option<Json> {
    Some(json!({
        "joined": c.is_joined(),
        "server": c.server_id(),
        "house": c.server_name(),
        "person": c.person_name(),
        "home": c.home(),
        "away": c.away(),
        "device": c.device_name(),
        "interval": sync::minutes(store),
    }))
}

fn today_text() -> String {
    let (y, m, d) = crate::today();
    format!("{y:04}-{m:02}-{d:02}")
}

/// The file with the parts ticked: saved where the person picks (or shared), locked with `password`.
fn export(
    win: &ClockWindow,
    st: &Rc<RefCell<St>>,
    phone: &dyn AppPhone,
    parts: &[String],
    password: Option<&str>,
    share: bool,
) {
    let bytes = {
        let mut s = st.borrow_mut();
        let _ = client(&mut s, phone);
        let prefs = s.saved.shared.to_prefs();
        let connect = connect_json(&s);
        yours::export(&export_from(&s, connect, &prefs), parts)
    };
    let Some(plain) = bytes else {
        say(win, Some(word("plenty_move_failed").to_string()));
        return;
    };
    let mut name = yours::file_name(&today_text());
    let bytes = match password {
        Some(p) => match plenty_crypto::locked::lock(p, &plain, plenty_crypto::locked::ROUNDS) {
            Ok(b) => {
                name.push_str(plenty_backup::schedule::LOCKED);
                b
            }
            Err(_) => {
                say(win, Some(word("plenty_move_failed").to_string()));
                return;
            }
        },
        None => plain,
    };
    if share {
        if let Err(e) = phone.share_file(&name, &bytes) {
            say(win, Some(e));
        }
    } else {
        phone.save_file(&name, "application/octet-stream", bytes);
    }
}

/// A file picked to bring in: opened (asking for its password when it's locked), then its parts offered.
fn file_in(
    win: &ClockWindow,
    st: &Rc<RefCell<St>>,
    phone: &dyn AppPhone,
    bytes: Vec<u8>,
    how: &str,
) {
    if yours::is_locked(&bytes) {
        st.borrow_mut().p3.locked = Some((bytes, how.to_string()));
        let g = win.global::<P3G>();
        g.set_open_title(word("plenty_protect_open_title").into());
        g.set_open_label(word("plenty_protect_password").into());
        g.set_open_text("".into());
        g.set_open_problem("".into());
        win.set_dialog(32);
        return;
    }
    // something shared with you (another phone's Send once)
    if let Ok(text) = std::str::from_utf8(&bytes) {
        if clock::share::is_shared(text) {
            take_shared(win, st, phone, text);
            return;
        }
    }
    match yours::open(&bytes) {
        Ok(o) => {
            if how == "move" {
                let parts = o.parts.clone();
                bring_in(win, st, phone, &o, &parts);
            } else {
                let picks = o.parts.iter().map(|p| (p.clone(), true)).collect();
                show_pick(
                    win,
                    st,
                    Pick::Import(o),
                    picks,
                    &w("plenty_data_choose_import"),
                    &w("plenty_pick_import_intro"),
                    &w("plenty_everything_import"),
                );
            }
        }
        Err(e) => say(win, Some(e)),
    }
}

fn bring_in(
    win: &ClockWindow,
    st: &Rc<RefCell<St>>,
    phone: &dyn AppPhone,
    o: &yours::Opened,
    parts: &[String],
) {
    let mut s = st.borrow_mut();
    let joined = s.clock.store().as_deref().is_some_and(joined);
    // what's in the bin here stays there: nothing binned comes back live
    let mut here = s.clock.records.clone();
    here.extend(s.clock.bin(phone).into_iter().map(|b| b.record));
    let b = yours::bring_in(o, parts, &here, phone.now(), joined);
    for r in &b.added {
        s.clock.put_item(phone, &r.id, r.item.clone());
    }
    s.clock.put_in_bin(phone, &b.binned);
    if let Some(c) = &b.clock_settings {
        s.clock.settings.apply(c);
        s.clock.save_settings(phone);
    }
    if let Some(p) = b.prefs.as_ref().filter(|p| !p.is_empty()) {
        s.saved.shared = plenty_ui::shared::Shared::from_prefs(p);
        s.keep_saved();
        apply_theme(win, &s.saved.shared.choices, true, BAR, ACCENT);
        phone.secure_screen(s.saved.shared.hide_screens);
    }
    if let (Some(store), Some(m)) = (s.clock.store(), b.connect.as_ref().and_then(|c| c.interval)) {
        sync::set_minutes(&store, i64::from(m));
    }
    clock_logic::plan::replan(phone, &mut s.clock);
    say(win, Some(b.said.join("\n")));
    if win.get_screen() == 1 {
        show_settings(win, &s, phone);
    }
}

fn take_shared(win: &ClockWindow, st: &Rc<RefCell<St>>, phone: &dyn AppPhone, text: &str) {
    let mut s = st.borrow_mut();
    let got = clock::share::read(text, &s.clock.records, phone.now()).unwrap_or_default();
    for r in &got {
        s.clock.put_item(phone, &r.id, r.item.clone());
    }
    clock_logic::plan::replan(phone, &mut s.clock);
    say(win, Some(clock::share::read_words(got.len())));
    show_tab(win, &mut s, phone);
}

pub(crate) fn ask_password(win: &ClockWindow, st: &Rc<RefCell<St>>, purpose: &str) {
    st.borrow_mut().p3.pw_for = Some(purpose.to_string());
    let g = win.global::<P3G>();
    g.set_pw_pass("".into());
    g.set_pw_again("".into());
    g.set_pw_pass_problem("".into());
    g.set_pw_again_problem("".into());
    if purpose == "folder_pw" {
        g.set_pw_title(w("plenty_sync_password_title").into());
        g.set_pw_body(w("plenty_sync_password_body").into());
        g.set_pw_cancel(w("cancel").into());
        g.set_pw_main(w("plenty_sync_password_set").into());
        win.set_dialog(31);
        return;
    }
    if purpose == "backup" {
        g.set_pw_title(word("plenty_backup_password").into());
        g.set_pw_body(word("plenty_backup_password_info").into());
        g.set_pw_cancel(w("cancel").into());
    } else {
        g.set_pw_title(word("plenty_protect_title").into());
        g.set_pw_body(
            if purpose == "export" {
                w("clk_connect_locked")
            } else {
                word("plenty_protect_body").to_string()
            }
            .into(),
        );
        g.set_pw_cancel(
            if purpose == "export" {
                w("cancel")
            } else {
                word("plenty_protect_skip").to_string()
            }
            .into(),
        );
    }
    g.set_pw_main(word("plenty_protect_lock").into());
    win.set_dialog(31);
}

fn pw_done(win: &ClockWindow, st: &Rc<RefCell<St>>, phone: &dyn AppPhone) {
    let g = win.global::<P3G>();
    let (pass, again) = (g.get_pw_pass().to_string(), g.get_pw_again().to_string());
    g.set_pw_pass_problem("".into());
    g.set_pw_again_problem("".into());
    match plenty_ui::protect::check(&pass, &again) {
        Ok(()) => {}
        Err(plenty_ui::protect::Problem::Pass(p)) => {
            g.set_pw_pass_problem(p.into());
            return;
        }
        Err(plenty_ui::protect::Problem::Again(p)) => {
            g.set_pw_again_problem(p.into());
            return;
        }
    }
    win.set_dialog(0);
    let purpose = st.borrow_mut().p3.pw_for.take().unwrap_or_default();
    match purpose.as_str() {
        "backup" => {
            if let Err(e) = phone.set_backup_password(Some(&pass)) {
                say(win, Some(e));
            }
            show_settings(win, &st.borrow(), phone);
        }
        "folder_pw" => crate::othersync::folder_password(win, &st.borrow(), phone, &pass),
        "export" => {
            let parts = st.borrow().p3.export_parts.clone();
            export(win, st, phone, &parts, Some(&pass), false);
        }
        "move_save" | "move_share" => {
            export(
                win,
                st,
                phone,
                &yours::parts(),
                Some(&pass),
                purpose == "move_share",
            );
        }
        _ => {}
    }
}

fn pw_skipped(win: &ClockWindow, st: &Rc<RefCell<St>>, phone: &dyn AppPhone) {
    let purpose = st.borrow_mut().p3.pw_for.take().unwrap_or_default();
    if purpose == "move_save" || purpose == "move_share" {
        // a copy without a password: everything but the Plenty Connect details
        let parts: Vec<String> = yours::parts()
            .into_iter()
            .filter(|p| p != plenty_backup::everything::CONNECT)
            .collect();
        export(win, st, phone, &parts, None, purpose == "move_share");
    }
}

fn open_done(win: &ClockWindow, st: &Rc<RefCell<St>>, phone: &dyn AppPhone, pass: &str) {
    let Some((bytes, how)) = st.borrow().p3.locked.clone() else {
        win.set_dialog(0);
        return;
    };
    match plenty_crypto::locked::unlock(&bytes, pass) {
        Ok(plain) => {
            st.borrow_mut().p3.locked = None;
            win.set_dialog(0);
            file_in(win, st, phone, plain, &how);
        }
        Err(_) => win
            .global::<P3G>()
            .set_open_problem(word("plenty_protect_wrong").into()),
    }
}

fn move_nearby(win: &ClockWindow, st: &Rc<RefCell<St>>, phone: &dyn AppPhone) {
    let Some((host, package)) = phone.nearby() else {
        say(win, Some(word("plenty_move_no_wifi").to_string()));
        return;
    };
    let bytes = {
        let mut s = st.borrow_mut();
        let _ = client(&mut s, phone);
        let prefs = s.saved.shared.to_prefs();
        let parts: Vec<String> = yours::parts()
            .into_iter()
            .filter(|p| p != plenty_backup::everything::CONNECT)
            .collect();
        yours::export(&export_from(&s, None, &prefs), &parts)
    };
    let Some(bytes) = bytes else { return };
    match plenty_backup::lan::send(&host, &package, "Plenty Clock", bytes) {
        Ok((offer, sender)) => {
            show_code(
                win,
                word("plenty_move_nearby"),
                &offer.link(),
                word("plenty_move_nearby_qr"),
                &fill("plenty_move_nearby_hint", &["Plenty Clock"]),
            );
            st.borrow_mut().p3.share_words = None;
            let wk = win.as_weak();
            std::thread::spawn(move || {
                let sent = sender.join().unwrap_or(false);
                later(wk, move |win, _st, _phone| {
                    if win.get_dialog() == 33 {
                        win.set_dialog(0);
                    }
                    if sent {
                        say(win, Some(word("plenty_move_nearby_done").to_string()));
                    }
                });
            });
        }
        Err(_) => say(win, Some(word("plenty_move_no_wifi").to_string())),
    }
}

fn move_scan(win: &ClockWindow, phone: &dyn AppPhone) {
    let package = phone.nearby().map(|(_, p)| p).unwrap_or_default();
    let wk = win.as_weak();
    phone.scan_code(
        word("plenty_scan_receive_prompt"),
        Box::new(move |code| {
            let Some(code) = code else { return };
            // something small shared with you is in the code itself
            if clock::share::is_shared(&code) {
                later(wk, move |win, st, phone| take_shared(win, st, phone, &code));
                return;
            }
            let Some(offer) = plenty_backup::lan::Offer::parse(&code) else {
                later(wk, |win, _, _| {
                    say(win, Some(word("plenty_move_not_understood").to_string()))
                });
                return;
            };
            if !offer.app.is_empty()
                && offer.app.trim_end_matches(".debug") != package.trim_end_matches(".debug")
            {
                let who = if offer.name.is_empty() {
                    offer.app.clone()
                } else {
                    offer.name.clone()
                };
                later(wk, move |win, _, _| {
                    say(win, Some(fill("plenty_move_other_app", &[&who])))
                });
                return;
            }
            std::thread::spawn(move || {
                let mut got = Vec::new();
                match plenty_backup::lan::receive(&offer, &mut got) {
                    Ok(()) => later(wk, move |win, st, phone| {
                        file_in(win, st, phone, got, "move")
                    }),
                    Err(e) => {
                        let e = e.to_string();
                        later(wk, move |win, _, _| say(win, Some(e)));
                    }
                }
            });
        }),
    );
}

pub(crate) fn show_code(win: &ClockWindow, title: &str, text: &str, label: &str, line: &str) {
    let g = win.global::<P3G>();
    g.set_so_title(title.into());
    match plenty_ui::qr::rgba(text, 6) {
        Some((wd, ht, px)) => {
            let buf = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&px, wd, ht);
            g.set_so_code(slint::Image::from_rgba8(buf));
            g.set_so_has_code(true);
        }
        None => g.set_so_has_code(false),
    }
    g.set_so_code_label(label.into());
    g.set_so_line(line.into());
    g.set_so_another(word("plenty_send_another_way").into());
    g.set_so_done(word("plenty_done").into());
    win.set_dialog(33);
}

// ---------------------------------------------------------------- Share with someone

/// Share with someone: the alarms or cities chosen, as a Send once code (over Wi-Fi when too big), or words.
pub(crate) fn share(win: &ClockWindow, st: &Rc<RefCell<St>>, phone: &dyn AppPhone, ids: &[String]) {
    let s = st.borrow();
    let records: Vec<Record> = s
        .clock
        .records
        .iter()
        .filter(|r| ids.contains(&r.id))
        .cloned()
        .collect();
    let Some(first) = records.first() else { return };
    let title = match &first.item {
        Item::Alarm(a) if !a.label.trim().is_empty() => a.label.clone(),
        Item::Alarm(_) => w("clk_alarm"),
        Item::City(c) => c.name.clone(),
        Item::Timer(t) if !t.label.trim().is_empty() => t.label.clone(),
        _ => w("app_launcher_name"),
    };
    let text = clock::share::payload(&records, || clock_logic::keep::new_id(None), phone.now())
        .to_string();
    let tz = clock_logic::plan::tz(phone);
    let h24 = s.look(phone).h24;
    let words = clock::share::words(&records, &tz, phone.now(), h24);
    drop(s);
    let nearby = phone.nearby();
    let plan = plenty_ui::send_once::plan(&title, &text, || {
        let (host, package) = nearby?;
        let (offer, _sender) =
            plenty_backup::lan::send(&host, &package, "Plenty Clock", text.clone().into_bytes())
                .ok()?;
        Some(offer.link())
    });
    st.borrow_mut().p3.share_words = Some((title.clone(), words));
    match &plan.qr {
        Some(q) => show_code(win, &plan.title, q, &plan.qr_label, &plan.line),
        None => {
            let g = win.global::<P3G>();
            g.set_so_title(plan.title.clone().into());
            g.set_so_has_code(false);
            g.set_so_line(plan.line.clone().into());
            g.set_so_another(plan.another_way.clone().into());
            g.set_so_done(plan.done.clone().into());
            win.set_dialog(33);
        }
    }
}

/// Share with someone, from a list of alarms (or the cities) to tick.
pub(crate) fn share_alarms(
    win: &ClockWindow,
    st: &Rc<RefCell<St>>,
    phone: &dyn AppPhone,
    ids: &[String],
) {
    if ids.len() == 1 {
        share(win, st, phone, ids);
        return;
    }
    let picks: Vec<(String, bool)> = {
        let s = st.borrow();
        let h24 = s.look(phone).h24;
        s.clock
            .alarms()
            .iter()
            .filter(|(id, _)| ids.iter().any(|i| i == id))
            .map(|(id, a)| {
                let t = clock::format::time_text(a.hour, a.minute, h24);
                let label = if a.label.is_empty() {
                    t
                } else {
                    format!("{t} · {}", a.label)
                };
                (format!("{id}|{label}"), true)
            })
            .collect()
    };
    show_pick(
        win,
        st,
        Pick::Share,
        picks,
        &w("clk_share_with_someone"),
        "",
        &w("clk_share"),
    );
}

// ---------------------------------------------------------------- Backups

/// Where a backup goes on this phone: the picked folder (locked with the backup password when there is one).
pub(crate) type ToFolder<'a> = &'a dyn Fn(&str, &[u8], &str, &str, usize) -> Result<String, String>;

/// Makes a backup now, from the app.
pub(crate) fn backup_now(s: &mut St, phone: &dyn AppPhone, now_asked: bool) -> String {
    let c = client(s, phone);
    let prefs = s.saved.shared.to_prefs();
    let connect = connect_json(s);
    let folder = |t: &str, e: &[u8], n: &str, l: &str, k: usize| phone.backup(t, e, n, l, k);
    let said = backup_run(
        &s.clock,
        &mut s.saved,
        &prefs,
        connect,
        c.as_deref(),
        &folder,
        phone.backup_password(),
        now_asked,
    );
    s.keep_saved();
    said
}

/// One backup (or none when it isn't due, with `now_asked` false): into the folder and/or the copy on Plenty
/// Connect (locked, of any size when the server takes it). Returns what happened in words ("" when not due).
#[allow(clippy::too_many_arguments)]
pub(crate) fn backup_run(
    clock: &Clock,
    saved: &mut crate::Saved,
    prefs: &serde_json::Map<String, Json>,
    connect: Option<Json>,
    client: Option<&Client>,
    folder: ToFolder<'_>,
    password: Option<String>,
    now_asked: bool,
) -> String {
    let now = now_ms();
    let field = |k: &str| saved.own.get(k).filter(|v| !v.is_empty()).cloned();
    let tree = field(backup_keys::TREE);
    let joined_now = client.is_some_and(Client::is_joined);
    let to_connect = field(backup_keys::TO_CONNECT).is_some() && joined_now;
    let every = field(backup_keys::EVERY).unwrap_or_else(|| "DAILY".into());
    let keep = plenty_backup::schedule::default_keep(
        plenty_backup::schedule::Every::from_name(&every),
        field(backup_keys::KEEP).and_then(|v| v.parse().ok()),
    );
    if !now_asked {
        let last = field(backup_keys::LAST)
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        if (tree.is_none() && !to_connect)
            || !plenty_backup::schedule::due(
                plenty_backup::schedule::Every::from_name(&every),
                last,
                now,
            )
        {
            return String::new();
        }
    }
    let tz = jiff::tz::TimeZone::system();
    let zoned = jiff::Timestamp::from_millisecond(now).map(|t| t.to_zoned(tz));
    let local_dt = zoned.as_ref().map(|z| z.datetime()).unwrap_or_default();
    let local = zoned
        .as_ref()
        .map(|z| z.strftime("%Y-%m-%d-%H%M").to_string())
        .unwrap_or_default();
    let from = yours::ExportFrom {
        records: &clock.records,
        settings: &clock.settings,
        prefs,
        connect,
        local: local_dt,
        now,
        version: env!("CARGO_PKG_VERSION"),
        bin: clock.bin_at(now),
    };
    let Some(export) = yours::export(&from, &yours::parts()) else {
        return word("plenty_move_failed").to_string();
    };
    let any_size = to_connect
        && client.is_some_and(|c| c.has_feature(plenty_backup::schedule::ANY_SIZE_FEATURE));
    let size = u64::try_from(export.len()).unwrap_or(u64::MAX);
    let plan = plenty_backup::schedule::plan(
        tree.is_some(),
        to_connect,
        password.is_some(),
        size,
        any_size,
    );
    let name = yours::file_name(local.get(..10).unwrap_or(&local));
    let result: Result<String, String> = match plan {
        Err(e) => Err(e.to_string()),
        Ok(p) => {
            use plenty_backup::schedule::Plan;
            let mut made = Ok(String::new());
            if matches!(p, Plan::Folder | Plan::FolderAndConnect) {
                if let Some(t) = &tree {
                    made = folder(t, &export, &name, &local, keep);
                }
            }
            if made.is_ok() && matches!(p, Plan::Connect | Plan::FolderAndConnect) {
                let locked = password.as_deref().and_then(|pw| {
                    plenty_crypto::locked::lock(pw, &export, plenty_crypto::locked::ROUNDS).ok()
                });
                let file = format!(
                    "{}{}",
                    plenty_backup::schedule::name_for(yours::KIND, &name, &local),
                    plenty_backup::schedule::LOCKED
                );
                made = match (locked, client) {
                    (Some(b), Some(c)) => c
                        .send_backup("clock", &file, &b, any_size)
                        .map(|_| file)
                        .map_err(|e| e.message),
                    _ => Err(word("plenty_move_failed").to_string()),
                };
            }
            made
        }
    };
    match &result {
        Ok(_) => {
            saved.own.insert(backup_keys::LAST.into(), now.to_string());
            saved.own.remove(backup_keys::PROBLEM);
        }
        Err(e) => {
            saved.own.insert(backup_keys::PROBLEM.into(), e.clone());
        }
    }
    match result {
        Ok(_) => word("plenty_backups_done").to_string(),
        Err(e) => e,
    }
}

// ---------------------------------------------------------------- Home Assistant

fn ha_entities(win: &ClockWindow, st: &Rc<RefCell<St>>, phone: &dyn AppPhone, choose_lights: bool) {
    let mut s = st.borrow_mut();
    let mode = clock_logic::ha::mode(&s.clock.settings);
    let c = client(&mut s, phone);
    let base = s.clock.settings.text("ha_address");
    let token = phone.ha_token().unwrap_or_default();
    say(win, Some(w("clk_ha_testing")));
    let wk = win.as_weak();
    std::thread::spawn(move || {
        let http = plenty_sync::http::UreqHttp::new();
        let resolve = plenty_sync::net::system_resolve;
        let found = match mode.as_str() {
            "server" => match &c {
                Some(c) => clock_logic::ha::Way::Server(c).entities(),
                None => Err(w("clk_ha_no_server")),
            },
            _ => clock_logic::ha::Way::Direct {
                base,
                token,
                http: &http,
                resolve: &resolve,
            }
            .entities(),
        };
        let server = mode == "server";
        later(wk, move |win, st, _phone| {
            let mut s = st.borrow_mut();
            match found {
                Err(e) => say(win, Some(e)),
                Ok(list) if !choose_lights => say(
                    win,
                    Some(if list.is_empty() {
                        w(if server {
                            "clk_ha_none_ticked"
                        } else {
                            "clk_ha_none_found"
                        })
                    } else {
                        w("clk_ha_works")
                    }),
                ),
                Ok(list) => {
                    if list.is_empty() {
                        say(
                            win,
                            Some(w(if server {
                                "clk_ha_ask_admin"
                            } else {
                                "clk_ha_none_found"
                            })),
                        );
                        return;
                    }
                    let chosen = clock_logic::ha::lights(&s.clock.settings);
                    let options: Vec<(String, String)> = list
                        .iter()
                        .filter(|(e, _)| {
                            clock_logic::ha::DOMAINS
                                .iter()
                                .any(|d| e.split('.').next() == Some(d))
                        })
                        .map(|(e, n)| {
                            let tick = if chosen.contains(e) { "✓ " } else { "" };
                            (e.clone(), format!("{tick}{n}"))
                        })
                        .collect();
                    s.p3.ha_entities = list;
                    crate::choose(
                        win,
                        &mut s,
                        "ha_lights",
                        &w("clk_wake_lights_which"),
                        options,
                        "",
                    );
                }
            }
        });
    });
}

/// The Home Assistant job (`ha:…`), in the background: through Plenty Connect or straight.
pub(crate) fn ha_job(
    phone: &dyn Phone,
    clock: &Clock,
    job: &str,
    client: Option<&Client>,
    token: Option<String>,
    device: &str,
) {
    let s = &clock.settings;
    let alarm = clock_logic::ha::job_alarm(job).and_then(|id| clock.alarm(id));
    let http = plenty_sync::http::UreqHttp::new();
    let resolve = plenty_sync::net::system_resolve;
    let r = match clock_logic::ha::mode(s).as_str() {
        "server" => match client {
            Some(c) => {
                clock_logic::ha::run(job, s, alarm, &clock_logic::ha::Way::Server(c), device)
            }
            None => Ok(()),
        },
        "direct" => clock_logic::ha::run(
            job,
            s,
            alarm,
            &clock_logic::ha::Way::Direct {
                base: s.text("ha_address"),
                token: token.unwrap_or_default(),
                http: &http,
                resolve: &resolve,
            },
            device,
        ),
        _ => Ok(()),
    };
    if r.is_err() {
        phone.log("home assistant: a call didn't work");
    }
}

// ---------------------------------------------------------------- wiring

fn wire(win: &ClockWindow, st: &Rc<RefCell<St>>, phone: Rc<dyn AppPhone>) {
    let g = win.global::<P3G>();
    macro_rules! g_on {
        ($set:ident, $body:expr) => {{
            let wk = win.as_weak();
            let st = st.clone();
            let phone = phone.clone();
            g.$set(move || {
                let Some(win) = wk.upgrade() else { return };
                let f: &dyn Fn(&ClockWindow, &Rc<RefCell<St>>, &dyn AppPhone) = &$body;
                f(&win, &st, phone.as_ref());
            });
        }};
    }
    g_on!(on_j_back, |win, st, phone| {
        win.set_screen(1);
        show_settings(win, &st.borrow(), phone);
    });
    g_on!(on_j_pressed, |win, st, phone| join_pressed(win, st, phone));
    {
        let st = st.clone();
        let wk = win.as_weak();
        g.on_pick_toggled(move |i, on| {
            let mut s = st.borrow_mut();
            if let Some(p) = usize::try_from(i).ok().and_then(|i| s.p3.picks.get_mut(i)) {
                p.1 = on;
            }
            if let Some(win) = wk.upgrade() {
                let g = win.global::<P3G>();
                let m = g.get_picks();
                if let (Ok(i), Some(mut item)) = (
                    usize::try_from(i),
                    m.row_data(usize::try_from(i).unwrap_or(0)),
                ) {
                    item.on = on;
                    m.set_row_data(i, item);
                }
            }
        });
    }
    g_on!(on_pick_done, |win, st, phone| pick_done(win, st, phone));
    g_on!(on_pw_done, |win, st, phone| pw_done(win, st, phone));
    g_on!(on_pw_skipped, |win, st, phone| pw_skipped(win, st, phone));
    {
        let wk = win.as_weak();
        let st = st.clone();
        let phone = phone.clone();
        g.on_open_done(move |pass| {
            if let Some(win) = wk.upgrade() {
                open_done(&win, &st, phone.as_ref(), &pass);
            }
        });
    }
    g_on!(on_so_another_way, |win, st, phone| {
        let words = st.borrow_mut().p3.share_words.take();
        if let Some((title, words)) = words {
            phone.share_text(&title, &words);
        }
        crate::othersync::code_closed();
        win.set_dialog(0);
    });
    g_on!(on_so_closed, |_win, st, _phone| {
        crate::othersync::code_closed();
        st.borrow_mut().p3.share_words = None;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_names() {
        assert_eq!(
            folder_name("content://com.android.externalstorage.documents/tree/primary%3ADocuments%2FBackups"),
            "Backups"
        );
        assert_eq!(folder_name("content://x/tree/primary%3A"), "Phone storage");
    }
}
