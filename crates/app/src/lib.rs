//! Plenty Clock in Rust (design handover 1.0.0): the screens wired to Clock's logic (`clock-logic`), the engine
//! (`clock`) and Plenty Core's pieces (`plenty-ui`, `plenty-shell`). Phase 1: the frame and its four tabs, first open,
//! the Alarms tab, the alarm editor with the sleep wheel, storing, ringing for real through the shell, and Settings
//! (Alarms and Ringing working; the other pages as far as phase 1 goes).

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use clock::format::time_text;
use clock::record::DEFAULT;
use clock::vibes::Vibe;
use clock_logic::editor::{self, Draft};
use clock_logic::keep::Clock;
use clock_logic::pages;
use clock_logic::phone::Phone;
use clock_logic::tab::{self, Look, Pin};
use clock_logic::{count, fill, w, warning, ACCENT, BAR};
use plenty_ui::region::Region;
use plenty_ui::settings::{ids, make, Page, Row, Value};
use plenty_ui::shared::{Ctx, Nav, Shared, Tapped};
use serde_json::{json, Map, Value as Json};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

// Slint's generated code isn't held to Clock's lints (it indexes and unwraps its own layout caches)
#[allow(
    clippy::all,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    missing_docs
)]
mod ui {
    slint::include_modules!();
}
pub use ui::*;

// Join Plenty Connect, the one join flow (Plenty Core 0.33.0): join_open, join_back and join_close
plenty_ui::join_glue!(ClockWindow);

plenty_ui::slint_glue!(ClockWindow, app_icon);
plenty_ui::colour_glue!(ClockWindow, 6);
plenty_ui::lock_glue!(ClockWindow);

#[cfg(target_os = "android")]
mod android;
mod help;
mod othersync;
mod phase2;
mod phase3;
mod widgets;

/// Clock's own icons (`ui/icons`, made from 0.20.4's), for its Settings rows and pinned items.
fn app_icon(name: &str) -> Option<&'static [u8]> {
    match name {
        "clk_alarm" | "alarm" => Some(include_bytes!("../ui/icons/alarm.svg")),
        "clk_bell" => Some(include_bytes!("../ui/icons/bell.svg")),
        "clk_sun" | "sun" => Some(include_bytes!("../ui/icons/sun.svg")),
        "clk_timer" | "timer" => Some(include_bytes!("../ui/icons/timer.svg")),
        "clk_world" | "world" => Some(include_bytes!("../ui/icons/world.svg")),
        "clk_moon" | "moon" => Some(include_bytes!("../ui/icons/moon.svg")),
        "clk_home" => Some(include_bytes!("../ui/icons/home.svg")),
        "pause" => Some(include_bytes!("../ui/icons/pause.svg")),
        "stopwatch" => Some(include_bytes!("../ui/icons/stopwatch.svg")),
        "calendar" => plenty_ui::icons::svg("clock"),
        _ => None,
    }
}

fn icon(name: &str) -> slint::Image {
    app_icon(name)
        .or_else(|| plenty_ui::icons::svg(name))
        .and_then(|b| slint::Image::load_from_svg_data(b).ok())
        .unwrap_or_default()
}

/// The app's own icon, for the Settings main page's header card.
const APP_ICON: &[u8] = include_bytes!("../../../docs/icon.svg");

/// What a sound picker hands back: the address and title, or None.
pub type Picked = Box<dyn FnOnce(Option<(String, String)>) + Send>;

/// What a list of voices is handed to: (name, words) each.
pub type Voices = Box<dyn FnOnce(Vec<(String, String)>) + Send>;

/// Places found by name, or the problem: (words, latitude, longitude) each.
type Found = Option<Result<Vec<(String, String, String)>, String>>;

/// What the app needs from the phone besides what Clock's logic needs (the shell on Android).
pub trait AppPhone: Phone {
    /// Join Plenty Connect's host (Plenty Core 0.33.0): the shell's, with whether Clock is joined, its own join
    /// (`now`: "Yes, use Plenty Connect", joining straight away; else a scanned or pasted link, shown first) and what
    /// it syncs. None off the phone.
    fn join_host(
        &self,
        _app: &str,
        _joined: Box<dyn Fn() -> bool>,
        _join: Box<dyn Fn(plenty_sync::link::JoinLink, bool) -> Result<(), String>>,
        _syncs: Vec<String>,
    ) -> Option<Rc<dyn plenty_ui::join_start::Host>> {
        None
    }
    /// Is this app genuine? (About): Some(true) signed with the Plenty app key, Some(false) not, None unknown.
    fn genuine(&self) -> Option<bool> {
        None
    }
    /// Opens a link (the privacy policy, feedback, Help).
    fn open_link(&self, url: &str);
    /// One of Android's own settings pages.
    fn open_system(&self, page: &str);
    /// Hide from screenshots.
    fn secure_screen(&self, on: bool);
    /// Starts noticing screenshot tries.
    fn watch_screenshots(&self) {}
    /// A screenshot was tried since last asked.
    fn screenshot_tried(&self) -> bool {
        false
    }
    /// The phone can say when a screenshot is tried.
    fn can_notice_screenshots(&self) -> bool {
        false
    }
    /// The phone's region ("AU").
    fn country(&self) -> String {
        "AU".into()
    }
    /// The phone's own 12 or 24-hour choice.
    fn phone_24(&self) -> Option<bool> {
        None
    }
    /// The first day of the week from the phone's calendar (1 = Sunday), for its own region or a chosen one.
    fn first_day(&self, _country: Option<&str>) -> Option<i32> {
        None
    }
    /// Android's version, for feedback.
    fn android(&self) -> String {
        String::new()
    }
    /// Copies text.
    fn copy(&self, _text: &str) {}
    /// Android's sound picker (or a sound file with `file`); `then` gets the address and title, or None.
    fn pick_sound(&self, file: bool, current: Option<String>, then: Picked);
    /// Whether Plenty Music is here and can choose what an alarm wakes you up to.
    fn music_can_wake(&self) -> bool {
        false
    }
    /// Plenty Music's own "wake up to" choice: (what to play, its name), None when backed out.
    fn pick_music(&self, then: Box<dyn FnOnce(Option<(String, String)>) + Send>) {
        then(None);
    }
    /// Clock's own ringing screen is showing: asks Plenty Music to play the ring's music now (when it has some).
    fn hand_over(&self) {}
    /// The phone's calendars (id, name).
    fn calendars(&self) -> Vec<(i64, String)> {
        Vec::new()
    }
    /// Android's fingerprint prompt: 1 recognised, 0 cancelled, -1 none set up.
    fn ask_fingerprint(&self, then: Box<dyn FnOnce(i32) + Send>);
    /// Shows the app over the lock screen and turns the screen on (ringing, "Are you awake?"), or stops.
    fn over_lock(&self, _on: bool) {}
    /// Keeps the screen on while Clock shows (the nightstand, Keep the screen on).
    fn keep_on(&self, _on: bool) {}
    /// The window's brightness (0.01 to 1), or the phone's own with None.
    fn brightness(&self, _level: Option<f32>) {}
    /// Hides the status and navigation bars (the nightstand), or shows them again.
    fn bars(&self, _hidden: bool) {}
    /// Android's share sheet with words.
    fn share_text(&self, _title: &str, _words: &str) {}
    /// Saves a file where the person picks (Android's "save as").
    fn save_file(&self, _name: &str, _kind: &str, _bytes: Vec<u8>) {}
    /// The phone's voices (name, words), read away from the screen's thread; `then` runs on any thread.
    fn voices(&self, then: Voices) {
        then(Vec::new());
    }
    /// The icon's shortcuts (id, words, icon, place).
    fn set_shortcuts(&self, _list: &[(String, String, String, String)]) {}
    /// Opens a calendar event in the phone's calendar app.
    fn open_event(&self, _id: i64) {}
    /// Plenty Connect's client over Clock's store (the Keystore key, this phone's group and install).
    fn client(&self, _store: std::sync::Arc<plenty_store::Store>) -> Option<plenty_sync::Client> {
        None
    }
    /// Another Plenty app here that's joined: its package and status.
    fn joined_here(&self) -> Option<(String, plenty_sync::family::Status)> {
        None
    }
    /// An app's name on the phone.
    fn app_label(&self, _pkg: &str) -> Option<String> {
        None
    }
    /// A one-time join link from another Plenty app here (Use Plenty Connect?, Welcome back).
    fn family_code(&self, _pkg: &str) -> Result<plenty_sync::link::JoinLink, String> {
        Err(String::new())
    }
    /// This phone's name ("Pixel 9a").
    fn device_name(&self) -> String {
        "Phone".into()
    }
    /// Runs Clock's background job `job` every `minutes` (at least 15), on a network.
    fn run_every(&self, _job: &str, _minutes: i64) {}
    /// Android's camera reading a QR code; `then` gets what it said.
    fn scan_code(&self, _prompt: &str, then: Box<dyn FnOnce(Option<String>) + Send>) {
        then(None);
    }
    /// What's on the clipboard.
    fn paste(&self) -> Option<String> {
        None
    }
    /// A file the person picks, read whole.
    fn open_file(&self, then: Box<dyn FnOnce(Option<Vec<u8>>) + Send>) {
        then(None);
    }
    /// Android's share sheet with a file.
    fn share_file(&self, _name: &str, _bytes: &[u8]) -> Result<(), String> {
        Err(String::new())
    }
    /// A folder the person picks (its address).
    fn pick_folder(&self, then: Box<dyn FnOnce(Option<String>) + Send>) {
        then(None);
    }
    /// One backup into a picked folder (locked with the backup password when there is one); its name.
    fn backup(
        &self,
        _tree: &str,
        _export: &[u8],
        _name: &str,
        _local: &str,
        _keep: usize,
    ) -> Result<String, String> {
        Err(String::new())
    }
    /// The backup password: whether one is kept, setting or forgetting it, and the password itself.
    fn has_backup_password(&self) -> bool {
        false
    }
    /// Sets (or forgets) the backup password.
    fn set_backup_password(&self, _password: Option<&str>) -> Result<(), String> {
        Err(String::new())
    }
    /// The backup password, when one is kept.
    fn backup_password(&self) -> Option<String> {
        None
    }
    /// This phone's Wi-Fi address and the app's package (Transfer and Send once over Wi-Fi).
    fn nearby(&self) -> Option<(String, String)> {
        None
    }
    /// Other ways to sync's place on this phone (pairs, the folder, the ledger), sealed by the Keystore.
    fn sync_keep(&self) -> Option<std::sync::Arc<plenty_sync::phone::keep::Keep>> {
        None
    }
    /// One sync with your other phones and the folder, away from the screen; `then` gets what happened.
    fn other_sync(
        &self,
        _listen_ms: i64,
        _manual: bool,
        then: Box<dyn FnOnce(plenty_sync::phone::runner::Ran) + Send>,
    ) {
        then(plenty_sync::phone::runner::Ran::default());
    }
    /// Pairing, away from the screen: shows a code (`scanned` None; `show` gets the link) or connects to a scanned
    /// one; `check` asks the person about the six digits; `then` gets the other phone's name or the problem.
    #[allow(clippy::type_complexity)]
    fn pair(
        &self,
        _scanned: Option<String>,
        _show: Box<dyn Fn(String) + Send + Sync>,
        _check: Box<dyn Fn(String, String) -> bool + Send + Sync>,
        _stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
        then: Box<dyn FnOnce(Result<String, plenty_sync::phone::runner::PairProblem>) + Send>,
    ) {
        then(Err(plenty_sync::phone::runner::PairProblem::NoWifi));
    }
    /// The pairings Clock's sister apps here have and Clock doesn't (away from the screen).
    fn pair_offers(
        &self,
        _mine: Vec<String>,
        then: Box<dyn FnOnce(Vec<plenty_sync::family::PairOffer>) + Send>,
    ) {
        then(Vec::new());
    }
    /// Which sister apps here use the pairing `id` (away from the screen).
    fn pair_used_by(&self, _id: String, then: Box<dyn FnOnce(Vec<String>) + Send>) {
        then(Vec::new());
    }
    /// Unpairs `id` in every sister app here too.
    fn unpair_everywhere(&self, _id: String) {}
    /// Stops syncing through the folder (this phone's file comes out of it).
    fn stop_folder(&self) {}
    /// The Home Assistant token, sealed by the Keystore (0.20.4's own place).
    fn ha_token(&self) -> Option<String> {
        None
    }
    /// Keeps (or forgets) the Home Assistant token.
    fn set_ha_token(&self, _token: Option<&str>) -> Result<(), String> {
        Err(String::new())
    }
}

/// The person's look, region and App lock, in the app's usual folder (`clock-app.json`), with the Kotlin apps' keys.
#[derive(Debug, Clone, Default)]
struct Saved {
    shared: Shared,
    lock: plenty_ui::lock::Lock,
    /// This phone's own small things (the backup folder, how often, the copy on Plenty Connect).
    own: std::collections::BTreeMap<String, String>,
}

const SAVED_FILE: &str = "clock-app.json";

fn obj(v: Option<&Json>) -> Map<String, Json> {
    v.and_then(Json::as_object).cloned().unwrap_or_default()
}

fn load_saved(files: Option<&Path>) -> Saved {
    let text = files.and_then(|f| std::fs::read_to_string(f.join(SAVED_FILE)).ok());
    let Some(text) = text else {
        return files.map(take_over_saved).unwrap_or_default();
    };
    let v: Json = serde_json::from_str(&text).unwrap_or(Json::Null);
    Saved {
        shared: Shared::from_prefs(&obj(v.get("Prefs"))),
        lock: plenty_ui::lock::Lock::from_prefs(&obj(v.get("lock"))),
        own: obj(v.get("own"))
            .into_iter()
            .filter_map(|(k, v)| Some((k, v.as_str()?.to_string())))
            .collect(),
    }
}

/// The first start after 0.20.4: its look, region and App lock (`Prefs`) and its backup settings
/// (`plenty_backups_here`), read once from its files, which are left where they are.
fn take_over_saved(files: &Path) -> Saved {
    let read = |name: &str| -> Map<String, Json> {
        files
            .parent()
            .map(|d| d.join("shared_prefs").join(format!("{name}.xml")))
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|x| plenty_store::takeover::read_prefs(&x).ok())
            .map(|m| m.iter().map(|(k, v)| (k.clone(), v.plain())).collect())
            .unwrap_or_default()
    };
    let prefs = read(plenty_store::takeover::MAIN_PREFS);
    let backups = read("plenty_backups_here");
    let mut own = std::collections::BTreeMap::new();
    let text = |k: &str| backups.get(k).and_then(Json::as_str).map(str::to_string);
    if let Some(t) = text("folder") {
        own.insert(phase3::backup_keys::TREE.to_string(), t);
    }
    if let Some(t) = text("every") {
        own.insert(phase3::backup_keys::EVERY.to_string(), t);
    }
    if backups.get("to_connect").and_then(Json::as_bool) == Some(true) {
        own.insert(phase3::backup_keys::TO_CONNECT.to_string(), "1".into());
    }
    if let Some(n) = backups.get("last").and_then(Json::as_i64) {
        own.insert(phase3::backup_keys::LAST.to_string(), n.to_string());
    }
    let saved = Saved {
        // nothing from 0.20.4 (a new install): the new install's look
        shared: if prefs.is_empty() {
            Shared::default()
        } else {
            Shared::from_prefs(&prefs)
        },
        lock: plenty_ui::lock::Lock::from_prefs(&prefs),
        own,
    };
    store_saved(Some(files), &saved);
    saved
}

fn store_saved(files: Option<&Path>, s: &Saved) {
    if let Some(f) = files {
        let v = json!({"Prefs": Json::Object(s.shared.to_prefs()), "lock": Json::Object(s.lock.to_prefs()), "own": s.own});
        let path = f.join(SAVED_FILE);
        let tmp = f.join(format!("{SAVED_FILE}.tmp"));
        if std::fs::write(&tmp, v.to_string()).is_ok() {
            let _ = std::fs::rename(tmp, path);
        }
    }
}

/// What a date being picked is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DateFor {
    Pause,
    SetDate,
}

/// Everything on screen and kept.
struct St {
    clock: Clock,
    saved: Saved,
    nav: Nav,
    chip: usize,
    chip_groups: Vec<String>,
    pins: Vec<Pin>,
    warning: Option<warning::Problem>,
    chosen: BTreeSet<String>,
    draft: Option<Draft>,
    asked_leave: bool,
    ptime: plenty_ui::pick::Time,
    pdate: plenty_ui::pick::Date,
    date_for: DateFor,
    /// An app list open in the choice dialog: what it's for, and its values.
    choosing: Option<(String, Vec<String>)>,
    /// What the text dialog is for.
    text_for: Option<String>,
    /// What the confirm dialog does.
    confirming: Option<String>,
    /// What Undo brings back.
    undo: Vec<String>,
    /// Permissions still to ask for after the first alarm was saved.
    asks: Vec<&'static str>,
    held_group: Option<String>,
    country: String,
    files: Option<PathBuf>,
    ss_back: i32,
    p2: phase2::P2,
    p3: phase3::P3,
    /// The region's first day of the week as the phone's calendar gave it last (for the shared Format page).
    first_day: std::cell::Cell<Option<i32>>,
    /// Is this app genuine? (About), asked once at the start.
    genuine: Option<bool>,
}

impl St {
    fn region(&self, phone: &dyn AppPhone) -> Region {
        let r = Region::new(
            self.saved.shared.region.clone(),
            &self.country,
            None,
            phone.phone_24(),
        );
        // the phone's own calendar says which day starts the week (Australia: Monday), as 0.20.4 read it
        let day = if r.follows_phone() {
            phone.first_day(None)
        } else {
            phone.first_day(Some(r.country()))
        };
        let r = r.with_phone_first_day(day);
        self.first_day.set(Some(r.defaults().first_day));
        r
    }

    fn look(&self, phone: &dyn AppPhone) -> Look {
        let r = self.region(phone);
        Look {
            h24: r.use_24_hour(),
            first_day: r.first_day(),
        }
    }

    fn keep_saved(&self) {
        store_saved(self.files.as_deref(), &self.saved);
    }

    fn ctx(&self) -> Ctx {
        Ctx {
            app: plenty_ui::settings::App {
                name: w("app_name"),
                description: w("clk_settings_line"),
                connect: true,
                other_sync: true,
                backups: true,
                bin: true,
                own: vec![pages::main_section()],
                notifications: true,
                permissions: true,
                advanced: false,
                help_page: Some("https://github.com/plentysoftware/plenty-clock#help".into()),
                version: env!("CARGO_PKG_VERSION").into(),
                home_assistant: true,
                widgets: vec![make::note(&w("clk_widgets_note"))],
                bottom_bar: true,
                export: Default::default(),
            },
            bar: BAR,
            accent: ACCENT,
            phone_country: self.country.clone(),
            phone_first_day: self.first_day.get(),
            today: today(),
            licence: "GPL-3.0-only".into(),
            credits: vec![
                "Open-Meteo (CC BY 4.0)".into(),
                "Slint".into(),
                "jiff".into(),
                "serde_json".into(),
                "rusqlite".into(),
            ],
            internet: true,
            your_data: vec![],
            lock: (self.saved.lock.on, self.saved.lock.after_ms),
            // Going online: what Clock reaches, and only when (the handover's §8.13)
            online: vec![
                make::note(&w("clk_online_weather")),
                make::note(&w("clk_online_ha")),
            ],
            privacy: self.privacy(),
        }
    }

    /// The privacy round (Plenty Core's privacy_round): Clock goes online for the read-out's weather (Open-Meteo) and
    /// Home Assistant, so offline mode, a proxy or Tor for them, and What this app sent; Is this app genuine? in
    /// About. Not Share privately: what Clock shares is its own words and files (a stopwatch's times, a .csv).
    fn privacy(&self) -> plenty_ui::privacy::Privacy {
        let now = now_ms();
        let offset = jiff::Timestamp::from_millisecond(now)
            .map(|t| i64::from(t.to_zoned(jiff::tz::TimeZone::system()).offset().seconds()) * 1000)
            .unwrap_or(0);
        plenty_shell::privacy_round::privacy(privacy_pieces(), self.genuine, now, offset)
    }
}

pub(crate) fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn today() -> (i32, u32, u32) {
    jiff::Timestamp::from_millisecond(now_ms())
        .map(|t| {
            let d = t.to_zoned(jiff::tz::TimeZone::system()).date();
            (i32::from(d.year()), d.month() as u32, d.day() as u32)
        })
        .unwrap_or((2026, 1, 1))
}

fn strings(v: Vec<String>) -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from(
        v.into_iter().map(SharedString::from).collect::<Vec<_>>(),
    ))
}

fn colour(c: u32) -> slint::Color {
    slint::Color::from_rgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

fn own_page(st: &St, phone: &dyn AppPhone, id: &str) -> Option<Page> {
    if let Some(p) = othersync::page(st, phone, id) {
        return Some(p);
    }
    if let Some(p) = phase3::page(st, phone, id) {
        return Some(p);
    }
    if let Some(p) = pages::page(phone, &st.clock, id, phone.calendar_allowed()) {
        return Some(p);
    }
    let _ = id;
    None
}

type Life = Option<Box<dyn Fn(bool)>>;
type Hooked = Option<Box<dyn Fn()>>;

thread_local! {
    static LIFE: RefCell<Life> = const { RefCell::new(None) };
    static HOOKED: RefCell<Hooked> = const { RefCell::new(None) };
}

/// The alarm hook changed something while the app may be open: it looks again (on the screen's thread).
pub(crate) fn hooked() {
    let _ = slint::invoke_from_event_loop(|| {
        HOOKED.with(|h| {
            if let Some(f) = h.borrow().as_ref() {
                f();
            }
        });
    });
}

/// Android's Stop (false) and Start or Resume (true), from the app's start-up (android.rs).
pub(crate) fn lifecycle(back: bool) {
    LIFE.with(|l| {
        if let Some(f) = l.borrow().as_ref() {
            f(back);
        }
    });
}

fn menu(win: &ClockWindow, items: &[(String, bool)], which: i32) {
    let m: Vec<MenuItem> = items
        .iter()
        .map(|(t, danger)| MenuItem {
            title: t.clone().into(),
            line: SharedString::new(),
            ticked: false,
            danger: *danger,
        })
        .collect();
    win.set_menu_items(ModelRc::new(VecModel::from(m)));
    win.set_menu_was(which);
    win.set_menu(which);
}

/// Opens the choice dialog for one of the app's own lists: `options` are (value, words).
fn choose(
    win: &ClockWindow,
    st: &mut St,
    what: &str,
    title: &str,
    options: Vec<(String, String)>,
    chosen: &str,
) {
    let at = options.iter().position(|(v, _)| v == chosen).unwrap_or(0);
    win.set_choice_title(title.into());
    win.set_choice_index(at as i32);
    win.set_choice_options(strings(options.iter().map(|(_, n)| n.clone()).collect()));
    st.choosing = Some((
        what.to_string(),
        options.into_iter().map(|(v, _)| v).collect(),
    ));
    win.set_dialog(1);
}

#[allow(clippy::too_many_arguments)]
fn confirm(
    win: &ClockWindow,
    st: &mut St,
    then: &str,
    title: &str,
    body: &str,
    button: &str,
    cancel: &str,
    danger: bool,
) {
    st.confirming = Some(then.to_string());
    win.set_confirm_title(title.into());
    win.set_confirm_body(body.into());
    win.set_confirm_button(button.into());
    win.set_confirm_cancel(cancel.into());
    win.set_confirm_danger(danger);
    win.set_dialog(5);
}

fn ask_text(
    win: &ClockWindow,
    st: &mut St,
    what: &str,
    title: &str,
    label: &str,
    hint: &str,
    text: &str,
) {
    st.text_for = Some(what.to_string());
    win.set_text_title(title.into());
    win.set_text_label(label.into());
    win.set_text_hint(hint.into());
    win.set_text_text(text.into());
    // a secret is never shown as it's typed (the Home Assistant token)
    win.set_text_hidden(what == "ha_token");
    win.set_dialog(22);
}

fn say(win: &ClockWindow, text: Option<String>) {
    if let Some(t) = text {
        win.set_can_undo(false);
        win.set_message(t.into());
    }
}

/// The Alarms tab, drawn afresh.
fn show_tab(win: &ClockWindow, st: &mut St, phone: &dyn AppPhone) {
    let look = st.look(phone);
    st.clock.state.h24 = look.h24;
    if st.chip > st.clock.groups().len() {
        st.chip = 0;
    }
    let v = tab::view(phone, &st.clock, st.chip, &st.chosen, look);
    win.set_chips(strings(v.chips));
    win.set_chip(st.chip as i32);
    st.chip_groups = v.chip_groups;
    match &v.warning {
        Some(c) => {
            win.set_warning_shown(true);
            win.set_warning_title(w("clk_warn_title").into());
            win.set_warning_line(c.line.clone().into());
            win.set_warning_more(c.more.clone().into());
            win.set_warning_fix(plenty_ui::warning::fix_it().into());
            st.warning = Some(c.worst);
        }
        None => {
            win.set_warning_shown(false);
            st.warning = None;
        }
    }
    st.pins = v.pinned.iter().map(|p| p.pin).collect();
    win.set_pinned(ModelRc::new(VecModel::from(
        v.pinned
            .iter()
            .map(|p| PinnedItem {
                text: p.text.clone().into(),
                icon: icon(p.icon),
                has_icon: true,
                spoken: SharedString::new(),
                tappable: p.pin != Pin::Next,
            })
            .collect::<Vec<_>>(),
    )));
    let lines: Vec<AlarmLine> = v
        .lines
        .iter()
        .map(|l| match l {
            tab::Line::Label {
                group,
                name,
                on,
                switch,
            } => AlarmLine {
                kind: 0,
                group: group.clone().into(),
                name: name.clone().into(),
                on: *on,
                switch: *switch,
                id: SharedString::new(),
                time: SharedString::new(),
                half: SharedString::new(),
                wake: false,
                line: SharedString::new(),
                days: ModelRc::default(),
                days_spoken: SharedString::new(),
                status: SharedString::new(),
                chosen: false,
                spoken: SharedString::new(),
            },
            tab::Line::Card(c) => AlarmLine {
                kind: 1,
                group: SharedString::new(),
                name: SharedString::new(),
                on: c.on,
                switch: false,
                id: c.id.clone().into(),
                time: c.time.clone().into(),
                half: c.half.clone().into(),
                wake: c.wake,
                line: c.line.clone().into(),
                days: day_model(&c.days),
                days_spoken: c.days_spoken.clone().into(),
                status: c.status.clone().into(),
                chosen: c.chosen,
                spoken: c.spoken.clone().into(),
            },
        })
        .collect();
    win.set_lines(ModelRc::new(VecModel::from(lines)));
    win.set_empty(v.empty);
    win.set_selecting(!st.chosen.is_empty());
    win.set_select_count(count("clk_selected", st.chosen.len() as i64).into());
}

fn day_model(days: &[plenty_ui::days::Day]) -> ModelRc<DayData> {
    ModelRc::new(VecModel::from(
        days.iter()
            .map(|d| DayData {
                day: d.day,
                letter: d.letter.clone().into(),
                name: d.name.clone().into(),
                on: d.on,
            })
            .collect::<Vec<_>>(),
    ))
}

fn row(id: &str, title: &str, line: &str, value: &str) -> EditRow {
    EditRow {
        id: id.into(),
        title: title.into(),
        line: line.into(),
        value: value.into(),
        kind: 0,
        on: false,
    }
}

fn switch_row(id: &str, title: &str, line: &str, on: bool) -> EditRow {
    EditRow {
        id: id.into(),
        title: title.into(),
        line: line.into(),
        value: SharedString::new(),
        kind: 1,
        on,
    }
}

fn challenge_name(v: &str) -> String {
    w(match v {
        "type" => "clk_challenge_type",
        "shake" => "clk_challenge_shake",
        _ => "clk_off",
    })
}

fn on_off_name(v: &str) -> String {
    w(match v {
        "on" | "true" => "clk_on_title",
        _ => "clk_off",
    })
}

/// The editor, drawn afresh from the draft.
fn show_editor(win: &ClockWindow, st: &St, phone: &dyn AppPhone) {
    let Some(d) = &st.draft else { return };
    let a = &d.alarm;
    let look = st.look(phone);
    let s = &st.clock.settings;
    win.set_ed_title(
        w(if d.id.is_some() {
            "clk_change_alarm"
        } else {
            "clk_new_alarm"
        })
        .into(),
    );
    win.set_ed_existing(d.id.is_some());
    win.set_ed_kinds(strings(vec![w("clk_type_wake"), w("clk_type_standard")]));
    win.set_ed_kind(if a.is_wake() { 0 } else { 1 });
    win.set_ed_kind_line(
        w(if a.is_wake() {
            "clk_type_wake_hint"
        } else {
            "clk_type_standard_hint"
        })
        .into(),
    );
    let full = time_text(a.hour, a.minute, look.h24);
    let (t, half) = match full.split_once(' ') {
        Some((t, h)) => (t.to_string(), h.to_string()),
        None => (full.clone(), String::new()),
    };
    win.set_ed_time(t.into());
    win.set_ed_half(half.into());
    let mut on = a.clone();
    on.on = true;
    let rings = tab::rings_in(phone, &st.clock, &on).unwrap_or_default();
    win.set_ed_time_spoken(format!("{}: {full}. {rings}", w("clk_change_time")).into());
    win.set_ed_rings(rings.into());
    win.set_ed_wake(a.is_wake());
    let wh = editor::wheel(a, look.h24);
    win.set_ed_moon(wh.moon);
    win.set_ed_sun(wh.sun);
    win.set_ed_arc(wh.arc.into());
    win.set_ed_tone(colour(wh.colour));
    win.set_ed_sleep(wh.sleep.into());
    win.set_ed_bed(wh.bed.into());
    win.set_ed_wheel_spoken(wh.spoken.into());
    win.set_ed_zone_words(wh.words.into());
    win.set_w_your_sleep(w("clk_sleep_goal").into());
    win.set_w_less(w("clk_less_15").into());
    win.set_w_more_sleep(w("clk_more_15").into());
    win.set_w_less_spoken(w("clk_sleep_less").into());
    win.set_w_more_spoken(w("clk_sleep_more").into());
    win.set_w_cycles(w("clk_sleep_cycles").into());
    win.set_ed_cycles(strings(wh.cycles));
    win.set_w_repeat(w("clk_repeat").into());
    let days = plenty_ui::days::week(look.first_day, |ui| {
        a.days.iter().any(|e| i32::from(*e) % 7 + 1 == ui)
    });
    win.set_ed_days(day_model(&days));
    win.set_ed_presets(strings(vec![
        w("clk_weekdays"),
        w("clk_weekends"),
        w("clk_every_day"),
        w("clk_once"),
    ]));
    win.set_ed_preset(match d.preset_lit() {
        "weekdays" => 0,
        "weekends" => 1,
        "every" => 2,
        "once" => 3,
        _ => -1,
    });
    // Details
    let sound = if a.sound.is_empty() {
        fill("clk_as_in_settings", &[&pages::sound_name(s)])
    } else if a.sound_name.trim().is_empty() {
        w("clk_a_sound")
    } else {
        a.sound_name.clone()
    };
    let pattern = match Vibe::parse(&a.pattern) {
        Some(v) => v.name(),
        None => fill("clk_as_in_settings", &[&s.vibration().name()]),
    };
    let snooze = if a.snooze == 0 {
        fill("clk_snooze_default", &[&s.int("snooze").to_string()])
    } else {
        fill("clk_min", &[&a.snooze.to_string()])
    };
    win.set_w_details(w("clk_details").into());
    win.set_ed_details(ModelRc::new(VecModel::from(vec![
        row("label", &w("clk_label"), "", &a.label),
        row("sound", &w("clk_sound"), "", &sound),
        switch_row("vibrate", &w("clk_vibrate"), "", a.vibrate),
        row("pattern", &w("clk_vibration_pattern"), "", &pattern),
        row("snooze", &w("clk_snooze_length"), "", &snooze),
    ])));
    // Waking up
    let mut waking = Vec::new();
    if a.is_wake() {
        waking.push(switch_row(
            "bedtime",
            &w("clk_bedtime_reminder"),
            &fill(
                "clk_bedtime_reminder_info",
                &[&s.int("bedtime_lead").to_string()],
            ),
            a.bedtime,
        ));
    }
    let settings_on = |k: &str| if s.bool(k) { "on" } else { "off" };
    waking.push(row(
        "challenge",
        &w("clk_challenge"),
        "",
        &editor::own_or_settings(&a.challenge, &s.text("challenge"), challenge_name),
    ));
    waking.push(row(
        "awake",
        &w("clk_awake_check"),
        "",
        &editor::own_or_settings(&a.awake, settings_on("awake_check"), on_off_name),
    ));
    waking.push(row(
        "readout",
        &w("clk_readout"),
        "",
        &editor::own_or_settings(&a.readout, settings_on("readout"), on_off_name),
    ));
    win.set_w_waking(w("clk_section_waking").into());
    win.set_ed_waking(ModelRc::new(VecModel::from(waking)));
    // More
    let group = st
        .clock
        .group(&a.group)
        .map(|g| g.name.clone())
        .unwrap_or_else(|| w("clk_no_group"));
    let mut more = vec![row("group", &w("clk_group"), "", &group)];
    if !a.days.is_empty() {
        let name = s.text("holidays_name");
        let line = if s.int("holidays_calendar") < 0 || name.trim().is_empty() {
            w("clk_skip_holidays_none")
        } else {
            fill("clk_skip_holidays_using", &[&name])
        };
        more.push(switch_row(
            "holidays",
            &w("clk_skip_holidays"),
            &line,
            a.holidays,
        ));
    }
    let date = clock::record::parse_date(&a.date)
        .map(|d| {
            plenty_ui::pick::Date::new(i32::from(d.year()), d.month() as u32, d.day() as u32)
                .shown()
                .words
        })
        .unwrap_or_else(|| w("clk_on_a_date_none"));
    more.push(row("date", &w("clk_on_a_date"), "", &date));
    win.set_w_more_section(w("clk_more").into());
    win.set_ed_more(ModelRc::new(VecModel::from(more)));
}

fn show_settings(win: &ClockWindow, st: &St, phone: &dyn AppPhone) {
    let cx = st.ctx();
    let page = st
        .nav
        .page(&st.saved.shared, &cx, &|id| own_page(st, phone, id));
    win.set_settings_title(page.title.clone().into());
    win.set_settings_header(
        if st.nav.query.trim().is_empty() {
            if st.nav.stack.is_empty() {
                w("app_home_name")
            } else {
                page.title.clone()
            }
        } else {
            String::new()
        }
        .into(),
    );
    win.set_settings_line(page.description.clone().into());
    let ic = st
        .nav
        .header_icon(&st.saved.shared, &cx, &|id| own_page(st, phone, id));
    let (img, has, is_app) = settings_header_icon(&ic, APP_ICON);
    win.set_settings_header_icon(img);
    win.set_settings_has_header_icon(has);
    win.set_settings_header_is_app(is_app);
    win.set_settings_sections(settings_sections(&page));
}

fn bin_title(r: &clock::record::Record, h24: bool) -> String {
    match &r.item {
        clock::record::Item::Alarm(a) => {
            let t = time_text(a.hour, a.minute, h24);
            if a.label.trim().is_empty() {
                format!("{} {t}", w("clk_alarm"))
            } else {
                format!("{t} · {}", a.label)
            }
        }
        clock::record::Item::Group(g) => format!("{}: {}", w("clk_group"), g.name),
        clock::record::Item::City(c) => c.name.clone(),
        clock::record::Item::Timer(t) => t.label.clone(),
        clock::record::Item::Laps(l) => l.name.clone(),
        clock::record::Item::Settings(_) => w("clk_settings"),
    }
}

fn show_bin(win: &ClockWindow, st: &St, phone: &dyn AppPhone) {
    let now = phone.now();
    let r = st.region(phone);
    let h24 = r.use_24_hour();
    let offset = clock_logic::plan::tz(phone)
        .to_offset(jiff::Timestamp::from_millisecond(now).unwrap_or(jiff::Timestamp::UNIX_EPOCH))
        .seconds()
        / 60;
    let items: Vec<BinItem> = st
        .clock
        .bin(phone)
        .iter()
        .map(|b| BinItem {
            title: bin_title(&b.record, h24).into(),
            line: plenty_ui::bin::line(b.at, now, i64::from(offset), &r.date_format(), h24).into(),
        })
        .collect();
    win.set_bin_items(ModelRc::new(VecModel::from(items)));
    let bw = plenty_ui::bin::words();
    win.set_bin_title(bw.title.into());
    win.set_bin_explain(bw.explain.into());
    win.set_bin_nothing(bw.nothing.into());
    win.set_bin_empty_label(bw.empty.into());
    win.set_bin_restore(bw.restore.into());
    win.set_bin_use(st.saved.shared.use_bin);
    win.set_bin_use_label(bw.use_label.into());
    win.set_bin_use_info(bw.use_info.into());
    win.set_bin_export_label(bw.export.into());
}

fn open_time(win: &ClockWindow, st: &mut St, phone: &dyn AppPhone, hour: u32, minute: u32) {
    st.ptime = plenty_ui::pick::Time::new(hour, minute);
    win.set_tp_title(w("clk_change_time").into());
    show_time(win, st, phone);
    win.set_dialog(20);
}

fn show_time(win: &ClockWindow, st: &St, phone: &dyn AppPhone) {
    let h24 = st.look(phone).h24;
    let t = st.ptime.shown(h24);
    win.set_tp_hour(t.hour.into());
    win.set_tp_minute(t.minute.into());
    win.set_tp_pm(t.pm);
    win.set_tp_h24(h24);
    win.set_tp_words(t.words.into());
}

fn open_date(
    win: &ClockWindow,
    st: &mut St,
    phone: &dyn AppPhone,
    what: DateFor,
    title: &str,
    start: (i32, u32, u32),
) {
    st.date_for = what;
    st.pdate = plenty_ui::pick::Date::new(start.0, start.1, start.2);
    win.set_dp_title(title.into());
    win.set_dp_order(ModelRc::new(VecModel::from(
        plenty_ui::pick::date_order(&st.region(phone).date_format()).to_vec(),
    )));
    show_date(win, st);
    win.set_dialog(21);
}

fn show_date(win: &ClockWindow, st: &St) {
    let d = st.pdate.shown();
    win.set_dp_day(d.day.into());
    win.set_dp_month(d.month.into());
    win.set_dp_year(d.year.into());
    win.set_dp_words(d.words.into());
}

/// A week from today, for Pause all alarms.
fn in_a_week(phone: &dyn AppPhone) -> (i32, u32, u32) {
    let tz = clock_logic::plan::tz(phone);
    let d = clock_logic::plan::day_of(phone.now() + 7 * 86_400_000, &tz);
    (i32::from(d.year()), d.month() as u32, d.day() as u32)
}

/// The next permission to ask for, after the first alarm was saved (notifications, exact alarms, full-screen), each
/// with its plain reason.
fn ask_next(win: &ClockWindow, st: &mut St, phone: &dyn AppPhone) {
    while let Some(next) = st.asks.first().copied() {
        let needed = match next {
            "notifications" => !phone.notifications_allowed(),
            "exact_alarms" => !phone.exact_allowed(),
            "full_screen" => !phone.full_screen_allowed(),
            _ => false,
        };
        if !needed {
            st.asks.remove(0);
            continue;
        }
        let (title, body) = match next {
            "notifications" => ("clk_ask_notifications_title", "clk_ask_notifications"),
            "exact_alarms" => ("clk_ask_exact_title", "clk_ask_exact"),
            _ => ("clk_ask_full_title", "clk_ask_full"),
        };
        confirm(
            win,
            st,
            "ask",
            &w(title),
            &w(body),
            &w("clk_ask_allow"),
            &w("plenty_default_later"),
            false,
        );
        return;
    }
}

fn open_editor(win: &ClockWindow, st: &mut St, phone: &dyn AppPhone, d: Draft) {
    st.draft = Some(d);
    st.asked_leave = false;
    show_editor(win, st, phone);
    win.set_screen(3);
}

fn close_editor(win: &ClockWindow, st: &mut St, phone: &dyn AppPhone) {
    st.draft = None;
    win.set_screen(0);
    show_tab(win, st, phone);
}

fn tabs_model() -> ModelRc<Tab> {
    let t = |label: &str, name: &str| Tab {
        label: w(label).into(),
        icon: icon(name),
        action: false,
    };
    ModelRc::new(VecModel::from(vec![
        t("clk_alarms", "alarm"),
        t("clk_world", "world"),
        t("clk_timer", "timer"),
        t("clk_stopwatch", "stopwatch"),
    ]))
}

/// Wires a callback: the window and the state inside, the phone beside.
macro_rules! on {
    ($win:ident, $st:ident, $phone:ident, $set:ident, || $body:block) => {
        on!($win, $st, $phone, $set, | | $body)
    };
    ($win:ident, $st:ident, $phone:ident, $set:ident, |$($arg:pat_param),*| $body:block) => {{
        let w2 = $win.as_weak();
        let $st = $st.clone();
        let $phone = $phone.clone();
        $win.$set(move |$($arg),*| {
            let Some($win) = w2.upgrade() else { return };
            let _ = (&$win, &$st, &$phone);
            $body
        });
    }};
}

/// Runs the app in `win`. `files`: the app's files folder (None on a computer).
pub fn run(
    win: &ClockWindow,
    files: Option<PathBuf>,
    phone: Rc<dyn AppPhone>,
    opened_at: Option<String>,
) {
    let clock = Clock::open(phone.as_ref(), files.as_deref());
    let saved = load_saved(files.as_deref());
    // offline mode, the proxy and What this app sent, from the start
    plenty_shell::privacy_round::start(files.clone(), privacy_pieces());
    let _ = plenty_shell::privacy_round::apply(&saved.shared);
    let first = !clock.state.first_done;
    let st = Rc::new(RefCell::new(St {
        clock,
        saved,
        nav: Nav::default(),
        chip: 0,
        chip_groups: vec![],
        pins: vec![],
        warning: None,
        chosen: BTreeSet::new(),
        draft: None,
        asked_leave: false,
        ptime: plenty_ui::pick::Time::new(7, 0),
        pdate: plenty_ui::pick::Date::new(2026, 12, 15),
        date_for: DateFor::Pause,
        choosing: None,
        text_for: None,
        confirming: None,
        undo: vec![],
        asks: vec![],
        held_group: None,
        country: phone.country(),
        files,
        ss_back: 0,
        p2: phase2::P2::default(),
        p3: phase3::P3::default(),
        first_day: std::cell::Cell::new(None),
        genuine: phone.genuine(),
    }));
    // Help and Send feedback
    {
        let st2 = st.clone();
        let app = move || st2.borrow().ctx().app;
        let p2 = phone.clone();
        let open_link = move |u: &str| {
            p2.open_link(u);
        };
        help::wire(win, app, open_link, |w: &ClockWindow, t: String| w.set_message(t.into()));
    }
    clock_logic::phone::make_channels(phone.as_ref());
    let apply = {
        let w = win.as_weak();
        let st = st.clone();
        let phone = phone.clone();
        move || {
            if let Some(win) = w.upgrade() {
                let mut s = st.borrow_mut();
                let c = &s.saved.shared.choices;
                apply_theme(&win, c, true, BAR, ACCENT);
                win.set_long_messages(c.long_messages);
                win.set_tab_labels(c.tab_labels == 0);
                let bar = c.bar.unwrap_or(BAR);
                let accent = c.accent.unwrap_or(ACCENT);
                s.clock.state.bar = bar;
                s.clock.state.accent = accent;
                show_tab(&win, &mut s, phone.as_ref());
            }
        }
    };
    apply();
    {
        // the rings, set again at start (the colours and clock last seen go with them)
        let mut s = st.borrow_mut();
        clock_logic::plan::replan(phone.as_ref(), &mut s.clock);
    }
    // words on screen
    win.set_tabs(tabs_model());
    win.set_w_settings(w("settings").into());
    win.set_w_more(w("clk_options").into());
    win.set_w_alarms(w("clk_alarms").into());
    win.set_w_world(w("clk_world").into());
    win.set_w_timer(w("clk_timer").into());
    win.set_w_stopwatch(w("clk_stopwatch").into());
    win.set_w_world_soon(w("clk_world_soon").into());
    win.set_w_timer_soon(w("clk_timer_soon").into());
    win.set_w_stopwatch_soon(w("clk_stopwatch_soon").into());
    win.set_w_empty(w("clk_no_alarms").into());
    win.set_w_empty_hint(w("clk_no_alarms_hint").into());
    win.set_w_new_alarm(w("clk_add_alarm").into());
    win.set_w_on(w("clk_on_title").into());
    win.set_w_off(w("clk_off").into());
    win.set_w_delete(w("clk_delete").into());
    win.set_w_delete_alarm(w("clk_delete").into());
    win.set_w_save(w("clk_save").into());
    win.set_ss_title(plenty_ui::words::word("plenty_core_screenshots_blocked_title").into());
    win.set_ss_body(fill("plenty_core_screenshots_blocked_body", &[&w("app_name")]).into());
    win.set_ss_question(fill("plenty_core_screenshots_allow_title", &[&w("app_name")]).into());
    win.set_ss_question_body(plenty_ui::words::word("plenty_core_screenshots_allow_body").into());
    win.set_ss_allow(plenty_ui::words::word("plenty_core_screenshots_allow").into());
    win.set_ss_keep_off(plenty_ui::words::word("plenty_core_screenshots_keep_off").into());
    phone.watch_screenshots();
    // first open (one screen, with Join Plenty Connect)
    let fo = plenty_ui::first_open::one_screen_join(&w("app_name"), &w("clk_promise"));
    win.set_fo_title(fo.title.into());
    win.set_fo_body(fo.body.into());
    win.set_fo_main(fo.main.into());
    win.set_fo_second(fo.second.into());
    win.set_fo_third(fo.third.into());
    win.set_fo_link(fo.link.into());
    // the launcher, the status bar's alarm and Android's Show alarms land on the Alarms tab; a shortcut, the tile, a
    // widget, a notification or the screen saver at their place
    win.set_tab(0);
    win.set_screen(if first { 2 } else { 0 });
    phase3::start(win, &st, phone.clone());
    if !first {
        // Welcome back, once the Alarms tab is up
        let wk = win.as_weak();
        let st2 = st.clone();
        let phone2 = phone.clone();
        slint::Timer::single_shot(std::time::Duration::from_millis(1500), move || {
            if let Some(win) = wk.upgrade() {
                phase3::maybe_welcome(&win, &st2, phone2.as_ref());
            }
        });
    }
    let start_fresh = {
        let st = st.clone();
        let phone = phone.clone();
        move |win: &ClockWindow| {
            let mut s = st.borrow_mut();
            s.clock.state.first_done = true;
            s.clock.save_state(phone.as_ref());
            win.set_screen(0);
            show_tab(win, &mut s, phone.as_ref());
        }
    };
    {
        let w2 = win.as_weak();
        let f = start_fresh.clone();
        let st2 = st.clone();
        let phone2 = phone.clone();
        win.on_fo_start(move || {
            if let Some(win) = w2.upgrade() {
                if win.get_fo_connect() {
                    phase3::first_open_yes(&win, &st2, phone2.as_ref());
                } else {
                    f(&win);
                }
            }
        });
    }
    {
        let w2 = win.as_weak();
        let f = start_fresh.clone();
        win.on_fo_backup(move || {
            if let Some(win) = w2.upgrade() {
                if win.get_fo_connect() {
                    // "No, set it up another way"
                    phase3::first_open_plain(&win);
                    return;
                }
                f(&win);
                phase3::soon(&win, |win, st, phone| {
                    let _ = phase3::action(win, st, phone, "move_from_file");
                });
            }
        });
    }
    {
        let w2 = win.as_weak();
        win.on_fo_join(move || {
            // Join Plenty Connect, the one join flow (Plenty Core 0.33.0), over first open
            if let Some(win) = w2.upgrade() {
                phase3::open_join(&win);
            }
        });
    }
    {
        let phone = phone.clone();
        win.on_fo_link_pressed(move || phone.open_link(plenty_ui::first_open::PRIVACY_URL));
    }
    // the frame
    on!(win, st, phone, on_tab_chosen, |i| {
        let mut s = st.borrow_mut();
        s.chosen.clear();
        let _ = i;
        phase2::refresh(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_tick, || {
        let mut s = st.borrow_mut();
        if s.draft.is_none() {
            s.clock.reload(phone.as_ref());
            phase2::refresh(&win, &mut s, phone.as_ref());
        }
    });
    on!(win, st, phone, on_dialog_closed, || {
        let mut s = st.borrow_mut();
        s.choosing = None;
        s.text_for = None;
        if s.confirming.as_deref() == Some("ask") {
            s.confirming = None;
            if !s.asks.is_empty() {
                s.asks.remove(0);
            }
        }
    });
    // the Alarms tab
    on!(win, st, phone, on_chip_chosen, |i| {
        let mut s = st.borrow_mut();
        s.chip = usize::try_from(i).unwrap_or(0);
        show_tab(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_chip_held, |i| {
        let mut s = st.borrow_mut();
        let g = usize::try_from(i)
            .ok()
            .and_then(|i| i.checked_sub(1))
            .and_then(|i| s.chip_groups.get(i).cloned());
        if let Some(g) = g {
            s.held_group = Some(g);
            menu(
                &win,
                &[(w("clk_rename"), false), (w("clk_remove_group"), true)],
                3,
            );
        }
    });
    on!(win, st, phone, on_warning_fix_it, || {
        let worst = st.borrow().warning;
        if let Some(p) = worst {
            say(&win, warning::fix(phone.as_ref(), p));
        }
    });
    on!(win, st, phone, on_pinned_tapped, |i| {
        let mut s = st.borrow_mut();
        let pin = usize::try_from(i).ok().and_then(|i| s.pins.get(i).copied());
        match pin {
            Some(Pin::Paused) => {
                let said = tab::resume(phone.as_ref(), &mut s.clock);
                say(&win, Some(said));
            }
            Some(Pin::Missed) => tab::clear_missed(phone.as_ref(), &mut s.clock),
            Some(Pin::Event) => {
                if let Some(e) = phone.next_event() {
                    phone.open_event(e.id);
                }
            }
            _ => {}
        }
        show_tab(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_group_toggled, |gid, on| {
        let mut s = st.borrow_mut();
        let said = tab::set_group_on(phone.as_ref(), &mut s.clock, &gid, on);
        say(&win, said);
        show_tab(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_card_tapped, |id| {
        let mut s = st.borrow_mut();
        let id = id.to_string();
        if !s.chosen.is_empty() {
            if !s.chosen.remove(&id) {
                s.chosen.insert(id);
            }
            show_tab(&win, &mut s, phone.as_ref());
            return;
        }
        if let Some(a) = s.clock.alarm(&id).cloned() {
            open_editor(&win, &mut s, phone.as_ref(), Draft::of(&id, &a));
        }
    });
    on!(win, st, phone, on_card_held, |id| {
        let mut s = st.borrow_mut();
        s.chosen.insert(id.to_string());
        show_tab(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_card_toggled, |id, on| {
        let mut s = st.borrow_mut();
        let said = tab::set_on(phone.as_ref(), &mut s.clock, &id, on);
        say(&win, said);
        show_tab(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_new_alarm, || {
        let mut s = st.borrow_mut();
        let mut d = Draft::new(phone.now());
        // a new alarm goes into the group whose chip is chosen
        if let Some(g) = s.chip.checked_sub(1).and_then(|i| s.chip_groups.get(i)) {
            d.alarm.group = g.clone();
            d.was.group = g.clone();
        }
        open_editor(&win, &mut s, phone.as_ref(), d);
    });
    on!(win, st, phone, on_tab_more, || {
        let s = st.borrow();
        let paused =
            clock::record::parse_date(&s.clock.settings.text("paused_until")).is_some_and(|d| {
                d > clock_logic::plan::day_of(phone.now(), &clock_logic::plan::tz(phone.as_ref()))
            });
        menu(
            &win,
            &[
                (
                    w(if paused {
                        "clk_resume_all"
                    } else {
                        "clk_pause_all"
                    }),
                    false,
                ),
                (w("clk_nap"), false),
                (w("clk_nightstand"), false),
                (w("clk_new_group"), false),
            ],
            1,
        );
    });
    on!(win, st, phone, on_select_close, || {
        let mut s = st.borrow_mut();
        s.chosen.clear();
        show_tab(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_select_delete, || {
        let mut s = st.borrow_mut();
        let ids: Vec<String> = s.chosen.iter().cloned().collect();
        let bin = s.saved.shared.use_bin;
        let said = tab::delete(phone.as_ref(), &mut s.clock, &ids, bin);
        s.chosen.clear();
        s.undo = if bin { ids } else { vec![] };
        win.set_message(said.into());
        win.set_can_undo(bin);
        show_tab(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_select_more, || {
        let s = st.borrow();
        let ids: Vec<String> = s.chosen.iter().cloned().collect();
        let mut items = vec![
            (w("clk_duplicate"), false),
            (w("clk_move_to_group"), false),
            (
                w(if tab::all_skipping(phone.as_ref(), &s.clock, &ids) {
                    "clk_dont_skip"
                } else {
                    "clk_skip_next"
                }),
                false,
            ),
            (w("clk_share_with_someone"), false),
        ];
        if tab::any_snoozed(phone.as_ref(), &s.clock, &ids) {
            items.push((w("clk_cancel_snooze"), false));
        }
        menu(&win, &items, 2);
    });
    on!(win, st, phone, on_undo, || {
        let mut s = st.borrow_mut();
        let ids = std::mem::take(&mut s.undo);
        if let Some(d) = s.draft.take() {
            // undone from the editor's delete: the editor's gone already
            let _ = d;
        }
        tab::undo_delete(phone.as_ref(), &mut s.clock, &ids);
        phase2::refresh(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_menu_picked, |i| {
        // PlentyMenu closes (menu 0) before it says which item: the menu last opened
        let which = win.get_menu_was();
        win.set_menu(0);
        let mut s = st.borrow_mut();
        if which >= 4 {
            phase2::menu_picked(&win, &mut s, phone.as_ref(), which, i);
            return;
        }
        let ids: Vec<String> = s.chosen.iter().cloned().collect();
        match (which, i) {
            (1, 0) => {
                let paused = clock::record::parse_date(&s.clock.settings.text("paused_until"))
                    .is_some_and(|d| {
                        d > clock_logic::plan::day_of(
                            phone.now(),
                            &clock_logic::plan::tz(phone.as_ref()),
                        )
                    });
                if paused {
                    let said = tab::resume(phone.as_ref(), &mut s.clock);
                    say(&win, Some(said));
                } else {
                    let start = in_a_week(phone.as_ref());
                    open_date(
                        &win,
                        &mut s,
                        phone.as_ref(),
                        DateFor::Pause,
                        &w("clk_pause_until_title"),
                        start,
                    );
                }
            }
            (1, 1) => {
                let options = tab::NAP_MINUTES
                    .iter()
                    .map(|m| (m.to_string(), fill("clk_min", &[&m.to_string()])))
                    .collect();
                choose(&win, &mut s, "nap", &w("clk_nap"), options, "30");
            }
            (1, 2) => {
                phase2::open_night(&win, &mut s, phone.as_ref());
                return;
            }
            (1, 3) => ask_text(
                &win,
                &mut s,
                "new_group",
                &w("clk_new_group"),
                &w("clk_group_name"),
                &w("clk_group_hint"),
                "",
            ),
            (2, 0) => {
                tab::copy(phone.as_ref(), &mut s.clock, &ids);
                s.chosen.clear();
                say(&win, Some(w("clk_copied_alarm")));
            }
            (2, 1) => {
                let mut options = vec![(String::new(), w("clk_not_in_group"))];
                options.extend(
                    s.clock
                        .groups()
                        .iter()
                        .map(|(id, g)| (id.to_string(), g.name.clone())),
                );
                choose(&win, &mut s, "move", &w("clk_move_to_group"), options, "");
            }
            (2, 2) => {
                let said = tab::toggle_skip(phone.as_ref(), &mut s.clock, &ids);
                s.chosen.clear();
                say(&win, Some(said));
            }
            (2, 3) => {
                s.chosen.clear();
                phase3::soon(&win, move |win, st, phone| {
                    phase3::share_alarms(win, st, phone, &ids)
                });
            }
            (2, 4) => {
                let said = tab::stop_snoozing(phone.as_ref(), &mut s.clock, &ids);
                s.chosen.clear();
                say(&win, Some(said));
            }
            (3, 0) => {
                let name = s
                    .held_group
                    .as_ref()
                    .and_then(|g| s.clock.group(g))
                    .map(|g| g.name.clone())
                    .unwrap_or_default();
                ask_text(
                    &win,
                    &mut s,
                    "rename_group",
                    &w("clk_rename_group"),
                    &w("clk_group_name"),
                    &w("clk_group_hint"),
                    &name,
                );
            }
            (3, 1) => {
                if let Some(g) = s.held_group.take() {
                    let bin = s.saved.shared.use_bin;
                    tab::remove_group(phone.as_ref(), &mut s.clock, &g, bin);
                    s.chip = 0;
                }
            }
            _ => {}
        }
        show_tab(&win, &mut s, phone.as_ref());
    });
    // the editor
    let leave = {
        let st = st.clone();
        let phone = phone.clone();
        move |win: &ClockWindow| {
            let mut s = st.borrow_mut();
            let changed = s.draft.as_ref().is_some_and(Draft::changed);
            if changed && !s.asked_leave {
                s.asked_leave = true;
                confirm(
                    win,
                    &mut s,
                    "leave",
                    &w("clk_discard_title"),
                    &w("clk_discard_body"),
                    &w("clk_discard"),
                    &w("clk_keep_editing"),
                    true,
                );
            } else {
                close_editor(win, &mut s, phone.as_ref());
            }
        }
    };
    {
        let w2 = win.as_weak();
        win.on_editor_back(move || {
            if let Some(win) = w2.upgrade() {
                leave(&win);
            }
        });
    }
    on!(win, st, phone, on_ed_kind_picked, |i| {
        let mut s = st.borrow_mut();
        if let Some(d) = s.draft.as_mut() {
            d.set_wake(i == 0);
        }
        show_editor(&win, &s, phone.as_ref());
    });
    on!(win, st, phone, on_ed_time_tapped, || {
        let mut s = st.borrow_mut();
        let (h, m) = s
            .draft
            .as_ref()
            .map_or((7, 0), |d| (d.alarm.hour, d.alarm.minute));
        open_time(
            &win,
            &mut s,
            phone.as_ref(),
            u32::try_from(h).unwrap_or(7),
            u32::try_from(m).unwrap_or(0),
        );
    });
    on!(win, st, phone, on_ed_dragged, |which, deg| {
        let mut s = st.borrow_mut();
        if let Some(d) = s.draft.as_mut() {
            if which == 0 {
                d.drag_moon(deg);
            } else {
                d.drag_sun(deg);
            }
        }
        show_editor(&win, &s, phone.as_ref());
    });
    on!(win, st, phone, on_ed_let_go, || {
        show_editor(&win, &st.borrow(), phone.as_ref());
    });
    on!(win, st, phone, on_ed_sleep_step, |by| {
        let mut s = st.borrow_mut();
        if let Some(d) = s.draft.as_mut() {
            d.sleep_step(i64::from(by));
        }
        show_editor(&win, &s, phone.as_ref());
    });
    on!(win, st, phone, on_ed_cycle, |i| {
        let mut s = st.borrow_mut();
        if let Some(d) = s.draft.as_mut() {
            d.pick_cycle(usize::try_from(i).unwrap_or(0));
        }
        show_editor(&win, &s, phone.as_ref());
    });
    on!(win, st, phone, on_ed_day, |day, on| {
        let mut s = st.borrow_mut();
        if let Some(d) = s.draft.as_mut() {
            d.toggle_day(day, on);
        }
        show_editor(&win, &s, phone.as_ref());
    });
    on!(win, st, phone, on_ed_preset_picked, |i| {
        let mut s = st.borrow_mut();
        if let Some(d) = s.draft.as_mut() {
            d.preset(
                ["weekdays", "weekends", "every", "once"]
                    .get(usize::try_from(i).unwrap_or(9))
                    .copied()
                    .unwrap_or("once"),
            );
        }
        show_editor(&win, &s, phone.as_ref());
    });
    on!(win, st, phone, on_ed_switch, |id, on| {
        let mut s = st.borrow_mut();
        if let Some(d) = s.draft.as_mut() {
            match id.as_str() {
                "vibrate" => d.alarm.vibrate = on,
                "bedtime" => d.alarm.bedtime = on,
                "holidays" => d.alarm.holidays = on,
                _ => {}
            }
        }
        show_editor(&win, &s, phone.as_ref());
    });
    on!(win, st, phone, on_ed_row, |id| {
        let mut s = st.borrow_mut();
        let Some(a) = s.draft.as_ref().map(|d| d.alarm.clone()) else {
            return;
        };
        let settings = s.clock.settings.clone();
        let as_in = |v: String| fill("clk_as_in_settings", &[&v]);
        match id.as_str() {
            "label" => ask_text(
                &win,
                &mut s,
                "label",
                &w("clk_label"),
                &w("clk_label"),
                &w("clk_label_hint"),
                &a.label,
            ),
            "sound" => {
                let mut options = vec![
                    (String::new(), as_in(pages::sound_name(&settings))),
                    ("pick".into(), w("clk_a_sound")),
                    ("file".into(), w("clk_your_own_file")),
                ];
                // waking up to Plenty Music (as 0.20.4), when Music is here to choose it
                if phone.music_can_wake() {
                    options.push(("music".into(), w("clk_wake_music")));
                }
                let chosen = if a.sound.is_empty() {
                    ""
                } else if clock::record::is_music(&a.sound) {
                    "music"
                } else {
                    "pick"
                };
                choose(&win, &mut s, "ed_sound", &w("clk_sound"), options, chosen);
            }
            "pattern" => {
                let mut options = vec![(String::new(), as_in(settings.vibration().name()))];
                options.extend(Vibe::ALL.iter().map(|v| (v.key().to_string(), v.name())));
                choose(
                    &win,
                    &mut s,
                    "ed_pattern",
                    &w("clk_vibration_pattern"),
                    options,
                    &a.pattern,
                );
            }
            "snooze" => {
                let mut options = vec![(
                    "0".to_string(),
                    fill("clk_snooze_default", &[&settings.int("snooze").to_string()]),
                )];
                options.extend(
                    [5, 10, 15, 20, 30]
                        .iter()
                        .map(|m| (m.to_string(), fill("clk_min", &[&m.to_string()]))),
                );
                choose(
                    &win,
                    &mut s,
                    "ed_snooze",
                    &w("clk_snooze_length"),
                    options,
                    &a.snooze.to_string(),
                );
            }
            "challenge" => {
                let options = vec![
                    (
                        DEFAULT.to_string(),
                        as_in(challenge_name(&settings.text("challenge"))),
                    ),
                    ("off".into(), w("clk_off")),
                    ("type".into(), w("clk_challenge_type")),
                    ("shake".into(), w("clk_challenge_shake")),
                ];
                choose(
                    &win,
                    &mut s,
                    "ed_challenge",
                    &w("clk_challenge"),
                    options,
                    &a.challenge,
                );
            }
            "awake" | "readout" => {
                let key = if id.as_str() == "awake" {
                    "awake_check"
                } else {
                    "readout"
                };
                let options = vec![
                    (
                        DEFAULT.to_string(),
                        as_in(on_off_name(if settings.bool(key) { "on" } else { "off" })),
                    ),
                    ("off".into(), w("clk_off")),
                    ("on".into(), w("clk_on_title")),
                ];
                let (what, title, now) = if id.as_str() == "awake" {
                    ("ed_awake", w("clk_awake_check"), a.awake.clone())
                } else {
                    ("ed_readout", w("clk_readout"), a.readout.clone())
                };
                choose(&win, &mut s, what, &title, options, &now);
            }
            "group" => {
                let mut options = vec![(String::new(), w("clk_no_group"))];
                options.extend(
                    s.clock
                        .groups()
                        .iter()
                        .map(|(id, g)| (id.to_string(), g.name.clone())),
                );
                choose(&win, &mut s, "ed_group", &w("clk_group"), options, &a.group);
            }
            "date" => {
                if a.date.is_empty() {
                    let start = in_a_week(phone.as_ref());
                    let start = clock::record::parse_date(&a.date)
                        .map(|d| (i32::from(d.year()), d.month() as u32, d.day() as u32))
                        .unwrap_or(start);
                    open_date(
                        &win,
                        &mut s,
                        phone.as_ref(),
                        DateFor::SetDate,
                        &w("clk_on_a_date"),
                        start,
                    );
                } else {
                    let options = vec![
                        ("change".to_string(), w("clk_change")),
                        (String::new(), w("clk_on_a_date_none")),
                    ];
                    choose(
                        &win,
                        &mut s,
                        "ed_date",
                        &w("clk_on_a_date"),
                        options,
                        "change",
                    );
                }
            }
            _ => {}
        }
    });
    on!(win, st, phone, on_ed_save, || {
        let mut s = st.borrow_mut();
        let Some(mut d) = s.draft.take() else { return };
        let (_, said) = d.save(phone.as_ref(), &mut s.clock);
        close_editor(&win, &mut s, phone.as_ref());
        say(&win, said);
        // the first alarm saved: ask for what alarms need, each with its reason
        if !s.clock.state.asked {
            s.clock.state.asked = true;
            s.clock.save_state(phone.as_ref());
            s.asks = vec!["notifications", "exact_alarms", "full_screen"];
            ask_next(&win, &mut s, phone.as_ref());
        }
    });
    on!(win, st, phone, on_ed_delete, || {
        let mut s = st.borrow_mut();
        confirm(
            &win,
            &mut s,
            "delete_alarm",
            &w("clk_delete_alarm"),
            &w("clk_delete_alarm_sure"),
            &w("clk_delete"),
            &w("cancel"),
            true,
        );
    });
    // the dialogs
    on!(win, st, phone, on_chose, |i| {
        let mut s = st.borrow_mut();
        if let Some((what, values)) = s.choosing.take() {
            let Some(v) = usize::try_from(i).ok().and_then(|i| values.get(i)).cloned() else {
                return;
            };
            let in_editor = what.starts_with("ed_");
            if phase2::chose(&win, &mut s, phone.as_ref(), &what, &v) {
                return;
            }
            if settings_chose(&win, &mut s, phone.as_ref(), &what, &v) {
                return;
            }
            if othersync::chose(&win, &mut s, phone.as_ref(), &what, &v) {
                return;
            }
            if phase3::chose(&win, &mut s, phone.as_ref(), &what, &v) {
                return;
            }
            match what.as_str() {
                "nap" => {
                    let said = tab::nap(phone.as_ref(), &mut s.clock, v.parse().unwrap_or(30));
                    say(&win, said);
                }
                "move" => {
                    let ids: Vec<String> = s.chosen.iter().cloned().collect();
                    tab::move_to_group(phone.as_ref(), &mut s.clock, &ids, &v);
                    s.chosen.clear();
                }
                "ed_pattern" => {
                    if let Some(d) = s.draft.as_mut() {
                        d.alarm.pattern = v;
                    }
                }
                "ed_snooze" => {
                    if let Some(d) = s.draft.as_mut() {
                        d.alarm.snooze = v.parse().unwrap_or(0);
                    }
                }
                "ed_challenge" => {
                    if let Some(d) = s.draft.as_mut() {
                        d.alarm.challenge = v;
                    }
                }
                "ed_awake" => {
                    if let Some(d) = s.draft.as_mut() {
                        d.alarm.awake = v;
                    }
                }
                "ed_readout" => {
                    if let Some(d) = s.draft.as_mut() {
                        d.alarm.readout = v;
                    }
                }
                "ed_group" => {
                    if let Some(d) = s.draft.as_mut() {
                        d.alarm.group = v;
                    }
                }
                "ed_date" => {
                    if v == "change" {
                        let start = s
                            .draft
                            .as_ref()
                            .and_then(|d| clock::record::parse_date(&d.alarm.date))
                            .map(|d| (i32::from(d.year()), d.month() as u32, d.day() as u32))
                            .unwrap_or_else(|| in_a_week(phone.as_ref()));
                        open_date(
                            &win,
                            &mut s,
                            phone.as_ref(),
                            DateFor::SetDate,
                            &w("clk_on_a_date"),
                            start,
                        );
                    } else if let Some(d) = s.draft.as_mut() {
                        d.set_date(None);
                    }
                }
                "ed_sound" | "set_sound" => {
                    if v.is_empty() {
                        if what == "ed_sound" {
                            if let Some(d) = s.draft.as_mut() {
                                d.alarm.sound.clear();
                                d.alarm.sound_name.clear();
                            }
                        } else {
                            s.clock.settings.reset("alarm_sound");
                            s.clock.settings.reset("alarm_sound_name");
                            s.clock.save_settings(phone.as_ref());
                            clock_logic::plan::replan(phone.as_ref(), &mut s.clock);
                        }
                    } else {
                        if v == "music" {
                            let w3 = win.as_weak();
                            phone.pick_music(Box::new(move |got| {
                                let Some((play, name)) = got else { return };
                                let _ = slint::invoke_from_event_loop(move || {
                                    if let Some(win) = w3.upgrade() {
                                        win.invoke_sound_picked(
                                            format!("{}{play}", clock::record::MUSIC_PREFIX).into(),
                                            format!("Plenty Music: {name}").into(),
                                            "ed_sound".into(),
                                        );
                                    }
                                });
                            }));
                            return;
                        }
                        let w3 = win.as_weak();
                        let target = what.clone();
                        phone.pick_sound(
                            v == "file",
                            None,
                            Box::new(move |got| {
                                let Some((address, title)) = got else { return };
                                let _ = slint::invoke_from_event_loop(move || {
                                    if let Some(win) = w3.upgrade() {
                                        win.invoke_sound_picked(
                                            address.into(),
                                            title.into(),
                                            target.into(),
                                        );
                                    }
                                });
                            }),
                        );
                    }
                }
                "holidays" => {
                    let id: i64 = v.parse().unwrap_or(-1);
                    let name = if id < 0 {
                        String::new()
                    } else {
                        phone
                            .calendars()
                            .into_iter()
                            .find(|(c, _)| *c == id)
                            .map(|(_, n)| n)
                            .unwrap_or_default()
                    };
                    let _ = s.clock.settings.set("holidays_calendar", &json!(id));
                    let _ = s.clock.settings.set("holidays_name", &json!(name));
                    s.clock.save_settings(phone.as_ref());
                    clock_logic::plan::replan(phone.as_ref(), &mut s.clock);
                    show_settings(&win, &s, phone.as_ref());
                }
                _ => {}
            }
            if in_editor {
                show_editor(&win, &s, phone.as_ref());
            } else if win.get_screen() == 0 {
                show_tab(&win, &mut s, phone.as_ref());
            } else if win.get_screen() == 1 {
                show_settings(&win, &s, phone.as_ref());
            }
            return;
        }
        let picked = s.nav.chose(usize::try_from(i).ok());
        drop(s);
        if let Some((k, v)) = picked {
            set_value(&win, &st, phone.as_ref(), &k, &v);
        }
        show_settings(&win, &st.borrow(), phone.as_ref());
    });
    on!(win, st, phone, on_sound_picked, |address, title, target| {
        let mut s = st.borrow_mut();
        let sound = clock::record::safe_sound(&address);
        let name: String = title.chars().take(clock::record::MAX_LABEL).collect();
        if target.as_str() == "timer" {
            let _ = s.clock.settings.set("timer_sound", &json!(sound));
            let _ = s.clock.settings.set("timer_sound_name", &json!(name));
            s.clock.save_settings(phone.as_ref());
            clock_logic::plan::replan(phone.as_ref(), &mut s.clock);
            show_settings(&win, &s, phone.as_ref());
        } else if target.as_str() == "ed_sound" {
            if let Some(d) = s.draft.as_mut() {
                d.alarm.sound = sound;
                d.alarm.sound_name = name;
            }
            show_editor(&win, &s, phone.as_ref());
        } else {
            let _ = s.clock.settings.set("alarm_sound", &json!(sound));
            let _ = s.clock.settings.set("alarm_sound_name", &json!(name));
            s.clock.save_settings(phone.as_ref());
            clock_logic::plan::replan(phone.as_ref(), &mut s.clock);
            show_settings(&win, &s, phone.as_ref());
        }
    });
    on!(win, st, phone, on_text_done, |text| {
        let what = st.borrow_mut().text_for.take().unwrap_or_default();
        if phase3::text_done(&win, &st, phone.as_ref(), &what, &text) {
            return;
        }
        let mut s = st.borrow_mut();
        if phase2::text_done(&win, &mut s, phone.as_ref(), &what, &text) {
            return;
        }
        if settings_text(&win, &mut s, phone.as_ref(), &what, &text) {
            return;
        }
        match what.as_str() {
            "label" => {
                if let Some(d) = s.draft.as_mut() {
                    d.set_label(&text);
                }
                show_editor(&win, &s, phone.as_ref());
            }
            "new_group" => {
                tab::new_group(phone.as_ref(), &mut s.clock, &text);
                show_tab(&win, &mut s, phone.as_ref());
            }
            "rename_group" => {
                if let Some(g) = s.held_group.take() {
                    tab::rename_group(phone.as_ref(), &mut s.clock, &g, &text);
                }
                show_tab(&win, &mut s, phone.as_ref());
            }
            _ => {}
        }
    });
    on!(win, st, phone, on_tp_stepped, |part, by| {
        let mut s = st.borrow_mut();
        s.ptime.step(part, by);
        show_time(&win, &s, phone.as_ref());
    });
    on!(win, st, phone, on_tp_half, |pm| {
        let mut s = st.borrow_mut();
        s.ptime.set_pm(pm);
        show_time(&win, &s, phone.as_ref());
    });
    on!(win, st, phone, on_tp_use, || {
        let mut s = st.borrow_mut();
        let t = s.ptime;
        if let Some(d) = s.draft.as_mut() {
            d.set_time(t.hour, t.minute);
        }
        show_editor(&win, &s, phone.as_ref());
    });
    on!(win, st, phone, on_dp_stepped, |part, by| {
        let mut s = st.borrow_mut();
        s.pdate.step(part, by);
        show_date(&win, &s);
    });
    on!(win, st, phone, on_dp_use, || {
        let mut s = st.borrow_mut();
        let d = s.pdate;
        let day = (
            i16::try_from(d.year).unwrap_or(2026),
            i8::try_from(d.month).unwrap_or(1),
            i8::try_from(d.day).unwrap_or(1),
        );
        match s.date_for {
            DateFor::Pause => {
                let said = tab::pause_until(phone.as_ref(), &mut s.clock, day);
                say(&win, said);
                if win.get_screen() == 1 {
                    show_settings(&win, &s, phone.as_ref());
                } else {
                    show_tab(&win, &mut s, phone.as_ref());
                }
            }
            DateFor::SetDate => {
                if let Some(dr) = s.draft.as_mut() {
                    dr.set_date(Some(day));
                }
                show_editor(&win, &s, phone.as_ref());
            }
        }
    });
    on!(win, st, phone, on_confirm_cancelled, || {
        let was = st.borrow_mut().confirming.take();
        if othersync::cancelled(was.as_deref()) {
            return;
        }
        if was.as_deref() == Some("welcome_yes") {
            // "No, leave separate": never asked again
            phase3::confirmed(&win, &st, phone.as_ref(), "welcome_no");
            return;
        }
        let mut s = st.borrow_mut();
        if was.as_deref() == Some("ask") {
            if !s.asks.is_empty() {
                s.asks.remove(0);
            }
            ask_next(&win, &mut s, phone.as_ref());
        }
    });
    on!(win, st, phone, on_confirmed, || {
        let then = st.borrow_mut().confirming.take();
        if let Some(t) = then.as_deref() {
            if othersync::confirmed(&win, &st, phone.as_ref(), t) {
                return;
            }
            if phase3::confirmed(&win, &st, phone.as_ref(), t) {
                return;
            }
            if phase2::confirmed(&win, &mut st.borrow_mut(), phone.as_ref(), t) {
                return;
            }
        }
        match then.as_deref() {
            Some("leave") => close_editor(&win, &mut st.borrow_mut(), phone.as_ref()),
            Some("delete_alarm") => {
                let mut s = st.borrow_mut();
                let id = s.draft.as_ref().and_then(|d| d.id.clone());
                if let Some(id) = id {
                    let bin = s.saved.shared.use_bin;
                    let said =
                        tab::delete(phone.as_ref(), &mut s.clock, std::slice::from_ref(&id), bin);
                    s.undo = if bin { vec![id] } else { vec![] };
                    close_editor(&win, &mut s, phone.as_ref());
                    win.set_message(said.into());
                    win.set_can_undo(bin);
                }
            }
            Some("ask") => {
                let mut s = st.borrow_mut();
                if !s.asks.is_empty() {
                    let next = s.asks.remove(0);
                    match next {
                        "notifications" => phone.ask("notifications"),
                        other => phone.open_page(other),
                    }
                }
                // the next one is asked when the app comes back
            }
            Some(BIN_OFF) => {
                let mut s = st.borrow_mut();
                s.saved.shared.use_bin = false;
                s.keep_saved();
                show_bin(&win, &s, phone.as_ref());
            }
            Some(EMPTY_BIN) => {
                let mut s = st.borrow_mut();
                s.clock.empty_bin(phone.as_ref());
                show_bin(&win, &s, phone.as_ref());
            }
            Some(t) => {
                let app = st.borrow().ctx().app;
                if let Some(d) = plenty_ui::actions::action(t, &app, &phone.android()) {
                    do_action(&win, &st, phone.as_ref(), d);
                }
            }
            None => {}
        }
    });
    // Settings
    on!(win, st, phone, on_open_settings, || {
        phase3::opening_settings(&st, phone.as_ref());
        let mut s = st.borrow_mut();
        s.nav = Nav::default();
        show_settings(&win, &s, phone.as_ref());
        win.set_screen(1);
    });
    on!(win, st, phone, on_settings_back, || {
        let mut s = st.borrow_mut();
        if s.nav.back() {
            show_settings(&win, &s, phone.as_ref());
        } else {
            win.set_screen(0);
            show_tab(&win, &mut s, phone.as_ref());
        }
    });
    on!(win, st, phone, on_settings_searched, |q| {
        let mut s = st.borrow_mut();
        s.nav.query = q.to_string();
        show_settings(&win, &s, phone.as_ref());
    });
    on!(win, st, phone, on_settings_toggled, |sec, r, _on| {
        let tapped = {
            let mut s = st.borrow_mut();
            let cx = s.ctx();
            let row = {
                let s2 = &*s;
                s2.nav.row(
                    &s2.saved.shared,
                    &cx,
                    &|id| own_page(s2, phone.as_ref(), id),
                    sec as usize,
                    r as usize,
                )
            };
            row.map(|row| (s.nav.tap(&row), row))
        };
        if let Some((Tapped::Set(k, v), row)) = tapped {
            let k = sends_key(k, &row);
            set_value(&win, &st, phone.as_ref(), &k, &v);
        }
        show_settings(&win, &st.borrow(), phone.as_ref());
    });
    on!(win, st, phone, on_settings_tapped, |sec, r| {
        let (tapped, row) = {
            let mut s = st.borrow_mut();
            let cx = s.ctx();
            let row = {
                let s2 = &*s;
                s2.nav.row(
                    &s2.saved.shared,
                    &cx,
                    &|id| own_page(s2, phone.as_ref(), id),
                    sec as usize,
                    r as usize,
                )
            };
            match row {
                Some(row) => (s.nav.tap(&row), Some(row)),
                None => (Tapped::Nothing, None),
            }
        };
        match tapped {
            Tapped::Opened => {
                let s = st.borrow();
                if s.nav.stack.last().map(String::as_str) == Some(ids::PRIVACY)
                    && s.saved.shared.ask_about_screenshots()
                    && !phone.can_notice_screenshots()
                {
                    drop(s);
                    st.borrow_mut().ss_back = 1;
                    win.set_screen(9);
                }
            }
            Tapped::Choose {
                title,
                options,
                chosen,
            } => {
                win.set_choice_title(title.into());
                win.set_choice_index(chosen as i32);
                win.set_choice_options(strings(options));
                win.set_dialog(1);
            }
            Tapped::Set(k, v) => {
                let k = match &row {
                    Some(r) => sends_key(k, r),
                    None => k,
                };
                set_value(&win, &st, phone.as_ref(), &k, &v)
            }
            Tapped::Action(id) => {
                // a paired phone, or another app's pairing: which one is its row
                if !othersync::row_action(&win, &st, phone.as_ref(), &id, r as usize) {
                    settings_action(&win, &st, phone.as_ref(), &id)
                }
            }
            Tapped::Colour => {
                if let Some(Row::Colour {
                    title,
                    key,
                    palette,
                    chosen,
                    ..
                }) = row.map(|r| r.base().clone())
                {
                    open_colour(&win, &title, key, &palette, chosen);
                }
            }
            // Transfer between devices' buttons and What's stored (Plenty Core 0.32.0): Clock's own answers
            Tapped::Move(m) => settings_action(&win, &st, phone.as_ref(), m.id()),
            // Help and About's links (Plenty Software, Help, the privacy policy)
            Tapped::Open(url) => phone.open_link(&url),
            // Plenty Connect's Join Plenty Connect: the one join flow
            Tapped::Join => phase3::open_join(&win),
            Tapped::Nothing => {}
        }
        if win.get_screen() == 1 {
            show_settings(&win, &st.borrow(), phone.as_ref());
        }
    });
    {
        let w2 = win.as_weak();
        let st2 = st.clone();
        let phone2 = phone.clone();
        wire_colour(win, move |key, c| {
            if let Some(win) = w2.upgrade() {
                set_value(&win, &st2, phone2.as_ref(), key, &Value::Int(i64::from(c)));
                show_settings(&win, &st2.borrow(), phone2.as_ref());
            }
        });
    }
    if st.borrow().saved.shared.hide_screens {
        phone.secure_screen(true);
    }
    phase2::wire(win, &st, &phone);
    {
        let mut s = st.borrow_mut();
        clock_logic::timers::first_presets(phone.as_ref(), &mut s.clock);
        widgets::shortcuts(phone.as_ref(), &s.clock);
        if !first {
            if let Some(place) = opened_at.as_deref() {
                phase2::open_at(win, &mut s, phone.as_ref(), place);
            }
        }
        phase2::ring_check(win, &mut s, phone.as_ref());
        phase2::awake_check(win, &mut s, phone.as_ref());
    }
    // the alarm hook, with the app open: a ring started or ended, shakes counted
    {
        let w2 = win.as_weak();
        let st2 = st.clone();
        let phone2 = phone.clone();
        HOOKED.with(|h| {
            *h.borrow_mut() = Some(Box::new(move || {
                let Some(win) = w2.upgrade() else { return };
                let Ok(mut s) = st2.try_borrow_mut() else {
                    return;
                };
                s.clock.reload(phone2.as_ref());
                if !phase2::ring_check(&win, &mut s, phone2.as_ref()) {
                    phase2::awake_check(&win, &mut s, phone2.as_ref());
                    phase2::refresh(&win, &mut s, phone2.as_ref());
                }
            }));
        });
    }
    // App lock
    {
        let st_get = st.clone();
        let st_put = st.clone();
        let w2 = win.as_weak();
        let phone2 = phone.clone();
        let phone3 = phone.clone();
        wire_lock(
            win,
            move || st_get.borrow().saved.lock.clone(),
            move |lock, outcome| {
                let mut s = st_put.borrow_mut();
                s.saved.lock = lock;
                s.keep_saved();
                if let Some(win) = w2.upgrade() {
                    if let Some(plenty_ui::lock::Outcome::On(said)) = outcome {
                        win.set_message(said.as_str().into());
                    }
                    if win.get_screen() == 1 {
                        show_settings(&win, &s, phone3.as_ref());
                    }
                }
            },
            move |then| phone2.ask_fingerprint(Box::new(move |a| then(a == 1))),
        );
    }
    // coming back to the app: the lock, the warning card checked again, the next permission
    {
        let w2 = win.as_weak();
        let st_life = st.clone();
        let phone2 = phone.clone();
        LIFE.with(|l| {
            *l.borrow_mut() = Some(Box::new(move |back| {
                let Some(win) = w2.upgrade() else { return };
                let now = now_ms();
                let Ok(mut s) = st_life.try_borrow_mut() else {
                    return;
                };
                if back {
                    if !win.get_lock_shown() && s.saved.lock.locks(now) {
                        let lock = s.saved.lock.clone();
                        drop(s);
                        open_lock(&win, plenty_ui::lock::Purpose::Open, &lock);
                        return;
                    }
                    if s.draft.is_none() {
                        s.clock.reload(phone2.as_ref());
                    }
                    if phase2::ring_check(&win, &mut s, phone2.as_ref()) {
                        return;
                    }
                    phase2::awake_check(&win, &mut s, phone2.as_ref());
                    if win.get_screen() == 0 {
                        phase2::refresh(&win, &mut s, phone2.as_ref());
                    } else if win.get_screen() == 1 {
                        show_settings(&win, &s, phone2.as_ref());
                    }
                    if win.get_dialog() == 0 && !s.asks.is_empty() {
                        ask_next(&win, &mut s, phone2.as_ref());
                    }
                } else if !win.get_lock_shown() {
                    s.saved.lock.left(now);
                    s.keep_saved();
                }
            }));
        });
        let lock = st.borrow().saved.lock.clone();
        if lock.locks(now_ms()) {
            open_lock(win, plenty_ui::lock::Purpose::Open, &lock);
        }
    }
    // a voice or a place for the read-out, found away from the screen's thread
    on!(win, st, phone, on_voices_ready, || {
        let mut s = st.borrow_mut();
        let list = VOICES.with(|v| v.borrow().clone());
        let mut options = vec![(String::new(), w("clk_readout_voice_best"))];
        if list.is_empty() {
            say(&win, Some(w("clk_voice_none")));
        }
        options.extend(list);
        let now = s.clock.settings.text("readout_voice");
        choose(
            &win,
            &mut s,
            "readout_voice",
            &w("clk_readout_voice"),
            options,
            &now,
        );
    });
    on!(win, st, phone, on_places_ready, || {
        let mut s = st.borrow_mut();
        match PLACES.with(|p| p.borrow_mut().take()) {
            Some(Ok(list)) if !list.is_empty() => {
                let options = list
                    .iter()
                    .map(|(n, _, _)| (n.clone(), n.clone()))
                    .collect();
                s.p2.weather_places = list;
                choose(
                    &win,
                    &mut s,
                    "weather_pick",
                    &w("clk_weather_place"),
                    options,
                    "",
                );
            }
            Some(Ok(_)) => say(&win, Some(w("clk_weather_not_found"))),
            Some(Err(e)) => say(&win, Some(e)),
            None => {}
        }
    });
    // the bin
    on!(win, st, phone, on_bin_restored, |i| {
        let mut s = st.borrow_mut();
        let bin = s.clock.bin(phone.as_ref());
        if let Some(b) = usize::try_from(i).ok().and_then(|i| bin.get(i)) {
            let id = b.record.id.clone();
            s.clock.put_back(phone.as_ref(), &id);
            clock_logic::plan::replan(phone.as_ref(), &mut s.clock);
        }
        show_bin(&win, &s, phone.as_ref());
    });
    on!(win, st, phone, on_bin_emptied, || {
        let mut s = st.borrow_mut();
        confirm(
            &win,
            &mut s,
            EMPTY_BIN,
            &w("plenty_bin_empty"),
            &w("plenty_bin_empty_sure"),
            &w("plenty_bin_empty"),
            &w("cancel"),
            true,
        );
    });
    on!(win, st, phone, on_bin_use_toggled, |on| {
        let mut s = st.borrow_mut();
        if on {
            s.saved.shared.use_bin = true;
            s.keep_saved();
            show_bin(&win, &s, phone.as_ref());
        } else {
            let (title, body, button, cancel) = plenty_ui::bin::turn_off();
            confirm(&win, &mut s, BIN_OFF, &title, &body, &button, &cancel, true);
            win.set_bin_use(true);
        }
    });
    on!(win, st, phone, on_bin_export, || {
        let s = st.borrow();
        let binned: Vec<clock::record::Record> = s
            .clock
            .bin(phone.as_ref())
            .into_iter()
            .map(|b| b.record)
            .collect();
        if binned.is_empty() {
            return;
        }
        let bytes = clock_logic::yours::bin_file(&binned, &s.clock.settings);
        let (y, m, d) = today();
        phone.save_file(
            &fill("clk_bin_export_name", &[&format!("{y:04}-{m:02}-{d:02}")]),
            "application/json",
            bytes,
        );
    });
    // Blocked for privacy (Plenty Core 0.11.0): after a screenshot was tried, asked once
    on!(win, st, phone, on_check_screenshot, || {
        if !st.borrow().saved.shared.ask_about_screenshots() || !phone.screenshot_tried() {
            return;
        }
        st.borrow_mut().ss_back = win.get_screen();
        win.set_screen(9);
    });
    for allow in [true, false] {
        let w2 = win.as_weak();
        let st = st.clone();
        let phone = phone.clone();
        let answer = move || {
            let Some(win) = w2.upgrade() else { return };
            let mut s = st.borrow_mut();
            s.saved.shared.answer_screenshots(allow);
            s.keep_saved();
            phone.secure_screen(s.saved.shared.hide_screens);
            win.set_screen(s.ss_back);
            if s.ss_back == 1 {
                show_settings(&win, &s, phone.as_ref());
            }
        };
        if allow {
            win.on_ss_allowed(answer);
        } else {
            win.on_ss_kept_off(answer);
        }
    }
}

const BIN_OFF: &str = "clk_bin_off";
const EMPTY_BIN: &str = "clk_empty_bin";

/// A Settings value: Clock's own (kept in device storage, rings planned again), a notification kind (Android's page
/// for it, since only Android turns a kind off), or a shared one.
/// A "What this app sends" switch says which kind it's for.
fn sends_key(k: String, row: &Row) -> String {
    match row.sends_kind() {
        Some(kind) if k == "plenty_connect_sends" => format!("plenty_connect_sends:{kind}"),
        _ => k,
    }
}

/// The privacy round's pieces Clock turns on (Plenty Core's docs/PRIVACY-ROUND.md): offline mode, a proxy or Tor
/// and What this app sent.
pub(crate) fn privacy_pieces() -> plenty_ui::privacy::Pieces {
    plenty_shell::privacy_round::online_pieces(false)
}

fn set_value(win: &ClockWindow, st: &Rc<RefCell<St>>, phone: &dyn AppPhone, key: &str, v: &Value) {
    if phase3::set_value(win, st, phone, key, v) {
        return;
    }
    if let Some((_, ch, _)) = pages::CHANNEL_ROWS.iter().find(|(k, _, _)| *k == key) {
        phone.open_page(&format!("channel:{ch}"));
        return;
    }
    if key == "next_event" && matches!(v, Value::Bool(true)) && !phone.calendar_allowed() {
        phone.ask("calendar");
    }
    let mut s = st.borrow_mut();
    if pages::set(phone, &mut s.clock, key, v) {
        return;
    }
    if key == "unlock_timeout_duration_ms" {
        if let Value::Int(ms) = v {
            s.saved.lock.after_ms = (*ms).max(0);
            s.keep_saved();
        }
        return;
    }
    if s.saved.shared.set(key, v) {
        s.keep_saved();
        if key == "plenty_secure_screen" {
            phone.secure_screen(s.saved.shared.hide_screens);
        }
        if key == "plenty_offline" || key == "plenty_proxy" {
            if let Some(problem) = plenty_shell::privacy_round::apply(&s.saved.shared) {
                win.set_message(problem.into());
            }
        }
        let c = s.saved.shared.choices.clone();
        apply_theme(win, &c, true, BAR, ACCENT);
        win.set_long_messages(c.long_messages);
        win.set_tab_labels(c.tab_labels == 0);
        s.clock.state.bar = c.bar.unwrap_or(BAR);
        s.clock.state.accent = c.accent.unwrap_or(ACCENT);
        clock_logic::plan::replan(phone, &mut s.clock);
    }
}

fn settings_action(win: &ClockWindow, st: &Rc<RefCell<St>>, phone: &dyn AppPhone, id: &str) {
    // What this app sent's Clear this list
    if plenty_shell::privacy_round::action(id) {
        return;
    }
    if othersync::action(win, st, phone, id) {
        return;
    }
    if phase3::action(win, st, phone, id) {
        return;
    }
    match id {
        "clk_alarm_sound" => {
            let mut s = st.borrow_mut();
            let options = vec![
                (String::new(), w("clk_default_sound")),
                ("pick".into(), w("clk_a_sound")),
                ("file".into(), w("clk_your_own_file")),
            ];
            let now = if s.clock.settings.text("alarm_sound").is_empty() {
                ""
            } else {
                "pick"
            };
            choose(win, &mut s, "set_sound", &w("clk_sound"), options, now);
        }
        "clk_holidays" => {
            if !phone.calendar_allowed() {
                phone.ask("calendar");
                say(win, Some(w("clk_holidays_pick")));
                return;
            }
            let mut s = st.borrow_mut();
            let mut options = vec![("-1".to_string(), w("clk_none"))];
            options.extend(
                phone
                    .calendars()
                    .into_iter()
                    .map(|(id, n)| (id.to_string(), n)),
            );
            if options.len() == 1 {
                say(win, Some(w("clk_holidays_none_found")));
            }
            let now = s.clock.settings.int("holidays_calendar").to_string();
            choose(
                win,
                &mut s,
                "holidays",
                &w("clk_holidays_calendar"),
                options,
                &now,
            );
        }
        "clk_paused" => {
            let mut s = st.borrow_mut();
            if s.clock.settings.text("paused_until").is_empty() {
                let start = in_a_week(phone);
                open_date(
                    win,
                    &mut s,
                    phone,
                    DateFor::Pause,
                    &w("clk_pause_until_title"),
                    start,
                );
            } else {
                let said = tab::resume(phone, &mut s.clock);
                say(win, Some(said));
            }
        }
        "clk_nightstand_open" => phase2::open_night(win, &mut st.borrow_mut(), phone),
        "clk_timer_sound" => {
            let mut s = st.borrow_mut();
            let options = vec![
                (String::new(), w("clk_default_sound")),
                ("pick".into(), w("clk_a_sound")),
                ("file".into(), w("clk_your_own_file")),
            ];
            let now = if s.clock.settings.text("timer_sound").is_empty() {
                ""
            } else {
                "pick"
            };
            choose(
                win,
                &mut s,
                "set_timer_sound",
                &w("clk_timer_sound"),
                options,
                now,
            );
        }
        "clk_readout_try" => {
            phone.run_job(clock_logic::readout::READOUT_JOB);
            say(win, Some(w("clk_readout_reading")));
        }
        "clk_readout_more_voices" => phone.open_system("tts"),
        "clk_weather_place" => {
            let mut s = st.borrow_mut();
            let now = s.clock.settings.text("weather_place");
            ask_text(
                win,
                &mut s,
                "weather_place",
                &w("clk_weather_place"),
                &w("clk_weather_place"),
                &w("clk_weather_place_hint"),
                &now,
            );
        }
        "clk_readout_name" => {
            let mut s = st.borrow_mut();
            let now = s.clock.settings.text("readout_name");
            ask_text(
                win,
                &mut s,
                "readout_name",
                &w("clk_readout_name"),
                &w("clk_readout_name"),
                &w("clk_readout_name_hint"),
                &now,
            );
        }
        "clk_readout_voice" => {
            say(win, Some(w("clk_readout_voices_loading")));
            let w3 = win.as_weak();
            phone.voices(Box::new(move |list| {
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(win) = w3.upgrade() {
                        VOICES.with(|v| *v.borrow_mut() = list);
                        win.invoke_voices_ready();
                    }
                });
            }));
        }
        "clk_screen_saver" => phone.open_system("dream"),
        "notifications" => {
            if phone.notifications_allowed() {
                phone.open_page("channel:ringing");
            } else {
                phone.ask("notifications");
            }
        }
        "full_screen" | "exact_alarms" | "battery" => phone.open_page(id),
        "calendar" => phone.ask("calendar"),
        "app_lock" => {
            let lock = st.borrow().saved.lock.clone();
            let purpose = if lock.on {
                plenty_ui::lock::Purpose::TurnOff
            } else {
                plenty_ui::lock::Purpose::TurnOn
            };
            open_lock(win, purpose, &lock);
        }
        "bin" => {
            show_bin(win, &st.borrow(), phone);
            win.set_screen(5);
        }
        other => {
            let app = st.borrow().ctx().app;
            match plenty_ui::actions::action(other, &app, &phone.android()) {
                Some(d) => do_action(win, st, phone, d),
                None => say(win, Some(w("clk_later_phase"))),
            }
        }
    }
}

thread_local! {
    static VOICES: RefCell<Vec<(String, String)>> = const { RefCell::new(Vec::new()) };
}

/// A line of text typed on one of Clock's Settings pages. True when it was one of these.
fn settings_text(
    win: &ClockWindow,
    st: &mut St,
    phone: &dyn AppPhone,
    what: &str,
    text: &str,
) -> bool {
    match what {
        "readout_name" => {
            let name: String = text.trim().chars().take(40).collect();
            let _ = st.clock.settings.set("readout_name", &json!(name));
            st.clock.save_settings(phone);
        }
        "weather_place" => {
            let name = text.trim().to_string();
            if name.is_empty() {
                for k in ["weather_place", "weather_lat", "weather_lon"] {
                    st.clock.settings.reset(k);
                }
                st.clock.save_settings(phone);
            } else {
                say(win, Some(w("clk_places_loading")));
                let w3 = win.as_weak();
                std::thread::spawn(move || {
                    let found = clock_logic::readout::find_places(
                        &|u| plenty_sync::http::fetch(u, 256 * 1024),
                        &name,
                    );
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(win) = w3.upgrade() {
                            PLACES.with(|p| *p.borrow_mut() = Some(found));
                            win.invoke_places_ready();
                        }
                    });
                });
                return true;
            }
        }
        _ => return false,
    }
    show_settings(win, st, phone);
    true
}

thread_local! {
    static PLACES: RefCell<Found> = const { RefCell::new(None) };
}

/// A choice made on one of Clock's Settings pages (a voice, a place, the timer sound). True when it was one of these.
fn settings_chose(
    win: &ClockWindow,
    st: &mut St,
    phone: &dyn AppPhone,
    what: &str,
    v: &str,
) -> bool {
    match what {
        "readout_voice" => {
            let _ = st.clock.settings.set("readout_voice", &json!(v));
            st.clock.save_settings(phone);
        }
        "weather_pick" => {
            let Some((name, lat, lon)) = st
                .p2
                .weather_places
                .iter()
                .find(|(n, _, _)| n == v)
                .cloned()
            else {
                return true;
            };
            let _ = st.clock.settings.set("weather_place", &json!(name));
            let _ = st.clock.settings.set("weather_lat", &json!(lat));
            let _ = st.clock.settings.set("weather_lon", &json!(lon));
            st.clock.save_settings(phone);
            say(win, Some(fill("clk_readout_place_found", &[&name])));
        }
        "set_timer_sound" => {
            if v.is_empty() {
                st.clock.settings.reset("timer_sound");
                st.clock.settings.reset("timer_sound_name");
                st.clock.save_settings(phone);
                clock_logic::plan::replan(phone, &mut st.clock);
            } else {
                let w3 = win.as_weak();
                phone.pick_sound(
                    v == "file",
                    None,
                    Box::new(move |got| {
                        let Some((address, title)) = got else { return };
                        let _ = slint::invoke_from_event_loop(move || {
                            if let Some(win) = w3.upgrade() {
                                win.invoke_sound_picked(
                                    address.into(),
                                    title.into(),
                                    "timer".into(),
                                );
                            }
                        });
                    }),
                );
                return true;
            }
        }
        _ => return false,
    }
    show_settings(win, st, phone);
    true
}

fn do_action(
    win: &ClockWindow,
    st: &Rc<RefCell<St>>,
    phone: &dyn AppPhone,
    d: plenty_ui::actions::Do,
) {
    use plenty_ui::actions::{Do, System};
    match d {
        Do::Open(url) => phone.open_link(&url),
        Do::Copy(text) => {
            phone.copy(&text);
            win.set_message(text.into());
        }
        Do::System(s) => phone.open_system(match s {
            System::Accessibility => "accessibility",
            System::Notifications => "notifications",
            System::AppDetails => "app",
        }),
        // Help and Send feedback, the app's own pages (Plenty Core 0.33.0)
        Do::Help => crate::help::open_help(win),
        Do::Feedback => crate::help::open_feedback(win, &st.borrow().ctx().app, &phone.android()),
        Do::Confirm {
            title,
            body,
            button,
            danger,
            then,
        } => {
            let mut s = st.borrow_mut();
            confirm(
                win,
                &mut s,
                &then,
                &title,
                &body,
                &button,
                &w("cancel"),
                danger,
            );
        }
        Do::ResetSettings => {
            let mut s = st.borrow_mut();
            // alarms, timers and cities stay; every alarm is set again afterwards
            s.saved.shared = Shared::default();
            s.keep_saved();
            s.clock.settings.reset_all();
            s.clock.save_settings(phone);
            clock_logic::plan::replan(phone, &mut s.clock);
            apply_theme(win, &s.saved.shared.choices, true, BAR, ACCENT);
            phone.secure_screen(s.saved.shared.hide_screens);
            show_settings(win, &s, phone);
        }
    }
}

/// The shell's alarm hook (Android only), opening what's kept the way the phone allows now.
pub fn alarm_event(phone: &dyn Phone, files: Option<&Path>, event: &plenty_shell::alarm::Event) {
    use plenty_shell::alarm::Event;
    match event {
        Event::Fired { .. } => phase2::SHAKES.store(0, std::sync::atomic::Ordering::Relaxed),
        Event::Shaken { count, .. } => {
            phase2::SHAKES.store(*count, std::sync::atomic::Ordering::Relaxed);
        }
        _ => {}
    }
    let mut clock = Clock::open(phone, files);
    clock_logic::events::handle(phone, &mut clock, event);
    hooked();
}

/// A button on one of Clock's notifications: "Turn off this time" (`off:<id>`), "I'm awake" (`awake:<id>`).
pub fn notification_action(phone: &dyn Phone, files: Option<&Path>, action: &str) {
    let mut clock = Clock::open(phone, files);
    if let Some(id) = action.strip_prefix("off:") {
        clock_logic::extras::turn_off(phone, &mut clock, id);
    } else if let Some(id) = action.strip_prefix("awake:") {
        clock_logic::extras::awake_yes(phone, &mut clock, id);
    }
    hooked();
}

/// What a background job may need from the phone besides Clock's logic (made by the shell's hook on Android).
pub struct Jobs<'a> {
    /// Plenty Connect's client.
    pub client: Option<plenty_sync::Client>,
    /// The Home Assistant token.
    pub ha_token: Option<String>,
    /// This phone's name (Home Assistant's events).
    pub device: String,
    /// One backup into the picked folder.
    pub folder: phase3::ToFolder<'a>,
    /// The backup password.
    pub password: Option<String>,
}

/// Clock's background jobs: the read-out and its weather, Plenty Connect's sync, Home Assistant's calls, backups.
pub fn background_job(
    phone: &dyn Phone,
    files: Option<&Path>,
    job: &str,
    jobs: Option<&Jobs<'_>>,
) -> bool {
    let mut clock = Clock::open(phone, files);
    let client = jobs.and_then(|j| j.client.as_ref());
    match job {
        clock_logic::readout::WEATHER_JOB => {
            clock_logic::readout::fetch_weather(phone, &clock);
        }
        clock_logic::readout::READOUT_JOB => clock_logic::readout::start(phone, &clock, false),
        clock_logic::sync::JOB | clock_logic::sync::JOB_EVERY => {
            if let (Some(c), Some(store)) = (client, clock.store()) {
                if c.is_joined() {
                    let out = clock_logic::sync::sync_once(phone, c, &store);
                    clock.reload(phone);
                    clock_logic::plan::replan(phone, &mut clock);
                    hooked();
                    return out.problem.is_none();
                }
            }
        }
        phase3::BACKUP_JOB => {
            if let Some(j) = jobs {
                let mut saved = load_saved(files);
                let prefs = saved.shared.to_prefs();
                let connect = match (client, clock.store()) {
                    (Some(c), Some(store)) => phase3::connect_json_of(c, &store),
                    _ => None,
                };
                let said = phase3::backup_run(
                    &clock,
                    &mut saved,
                    &prefs,
                    connect,
                    client,
                    j.folder,
                    j.password.clone(),
                    false,
                );
                if !said.is_empty() {
                    store_saved(files, &saved);
                }
            }
        }
        other if other.starts_with(clock_logic::ha::JOB) => {
            if let Some(j) = jobs {
                phase3::ha_job(phone, &clock, other, client, j.ha_token.clone(), &j.device);
            }
        }
        _ => {}
    }
    true
}

#[cfg(test)]
mod tests {
    #[test]
    fn icons_are_there() {
        for n in [
            "clk_alarm",
            "clk_bell",
            "clk_sun",
            "clk_timer",
            "clk_world",
            "clk_moon",
            "clk_home",
            "pause",
            "stopwatch",
        ] {
            assert!(super::app_icon(n).is_some(), "{n}");
        }
    }
}
