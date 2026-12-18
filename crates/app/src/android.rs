//! On Android: the app's start, the shell's hooks (the alarm hook among them), and the phone's side of
//! [`clock_logic::phone::Phone`] and [`crate::AppPhone`], all through Plenty Core's shell.

use std::rc::Rc;

use clock_logic::phone::{CalEvent, Channel, Note, Phone, Rows};
use plenty_shell::alarm::{Due, Ring};
use plenty_shell::beeps::Beeps;
use plenty_shell::phone::Phone as ShellPhone;
use plenty_sync::calendar_bridge::Zone;

use crate::ClockWindow;

/// The shell's phone, as Clock's logic and screens ask of it.
struct Android(&'static ShellPhone);

fn now() -> i64 {
    crate::now_ms()
}

/// The app's short name on Plenty Connect (the Kotlin `Connect.appKey`).
pub(crate) const APP: &str = "clock";

/// Plenty Connect's client over Clock's store: the Keystore key the Kotlin app made, this phone's group and install.
fn make_client(
    p: &ShellPhone,
    store: std::sync::Arc<plenty_store::Store>,
) -> Option<plenty_sync::Client> {
    let key =
        plenty_shell::android::KeystoreKey::for_phone(p, &plenty_shell::key_alias(APP)).ok()?;
    let info = plenty_sync::AppInfo {
        app: APP.into(),
        version: env!("CARGO_PKG_VERSION").into(),
        group: plenty_shell::phone::group(p),
        install: plenty_shell::phone::install(p),
    };
    Some(plenty_sync::Client::new(
        info,
        std::sync::Arc::new(plenty_sync::http::UreqHttp::new()),
        std::sync::Arc::new(key),
        store,
        std::sync::Arc::new(plenty_sync::SystemClock),
    ))
}

/// Where 0.20.4 sealed the Home Assistant token (Plenty Core's secret store reads the same format).
const HA_TOKEN: plenty_shell::secret::Sealed<'static> = plenty_shell::secret::Sealed {
    file: clock_logic::takeover::HA_TOKEN.0,
    alias: clock_logic::takeover::HA_TOKEN.1,
    pref: clock_logic::takeover::HA_TOKEN.2,
};

/// Other ways to sync's place (0.20.4's `<no-backup>/plenty_sync`, sealed by `plenty_sync_keys`), made once; 0.20.4's
/// status settings (`plenty_connect_othersync`) taken over the first time.
fn sync_keep(p: &ShellPhone) -> Option<std::sync::Arc<plenty_sync::phone::keep::Keep>> {
    static KEEP: std::sync::OnceLock<std::sync::Arc<plenty_sync::phone::keep::Keep>> =
        std::sync::OnceLock::new();
    if let Some(k) = KEEP.get() {
        return Some(k.clone());
    }
    let dir = p.no_backup()?.join("plenty_sync");
    let sealer = plenty_shell::secret::KeystoreSealer::sync(p).ok()?;
    let keep = plenty_sync::phone::keep::Keep::new(dir, Box::new(sealer));
    if !keep.has_status() {
        let xml = p
            .files()
            .and_then(|f| {
                f.parent()
                    .map(|d| d.join("shared_prefs/plenty_connect_othersync.xml"))
            })
            .and_then(|f| std::fs::read_to_string(f).ok());
        let prefs: serde_json::Map<String, serde_json::Value> = xml
            .and_then(|x| plenty_store::takeover::read_prefs(&x).ok())
            .map(|m| m.iter().map(|(k, v)| (k.clone(), v.plain())).collect())
            .unwrap_or_default();
        keep.take_over(&prefs);
    }
    Some(KEEP.get_or_init(|| std::sync::Arc::new(keep)).clone())
}

/// One sync with your other phones and the folder, here and now (a background job, or Sync now's thread).
fn other_sync_here(
    p: &ShellPhone,
    listen_ms: i64,
    manual: bool,
) -> plenty_sync::phone::runner::Ran {
    let (Some(keep), Ok(wifi)) = (sync_keep(p), plenty_shell::nearby::Wifi::new(p)) else {
        return plenty_sync::phone::runner::Ran::default();
    };
    let files = p.files();
    let open = |tree: &str| -> Option<Box<dyn plenty_sync::phone::folder::Folder + '_>> {
        Some(Box::new(plenty_shell::files::TreeFolder::new(p, tree)))
    };
    let password = || plenty_shell::secret::backup_password(p);
    let name = plenty_shell::phone::device_name(p);
    crate::othersync::run_here(
        &Hook(p),
        files.as_deref(),
        &keep,
        &wifi,
        &open,
        &password,
        &name,
        listen_ms,
        manual,
    )
}

/// One backup into a picked folder (Plenty Core's `schedule::run`, the password from the Keystore).
fn backup_into(
    phone: &ShellPhone,
    tree: &str,
    export: &[u8],
    export_name: &str,
    local: &str,
    keep: usize,
) -> Result<String, String> {
    use plenty_sync::phone::folder::Folder;
    let folder = plenty_shell::files::TreeFolder::new(phone, tree);
    let password = plenty_shell::secret::backup_password(phone);
    plenty_backup::schedule::run(
        export,
        clock_logic::yours::KIND,
        export_name,
        local,
        password.as_deref(),
        keep,
        |n| folder.write(None, n),
        || {
            folder
                .list(None)
                .map(|l| l.into_iter().map(|f| f.name).collect())
        },
        |n| folder.remove(None, n),
    )
    .map_err(|e| e.to_string())
}

fn zone_of(p: &ShellPhone) -> String {
    plenty_shell::zone::PhoneZone::new(p).id()
}

fn make_channel(p: &ShellPhone, ch: &Channel) {
    use plenty_shell::notify::{Channel as C, Importance};
    let c = if ch.ringing {
        C::ringing(ch.id, &ch.name)
    } else {
        C::new(
            ch.id,
            &ch.name,
            match ch.level {
                0 => Importance::Low,
                1 => Importance::Default,
                _ => Importance::High,
            },
        )
    };
    let _ = plenty_shell::notify::make_channel(p, &c);
}

fn holidays(p: &ShellPhone, cal: i64) -> Vec<(i16, i8, i8)> {
    use plenty_shell::calendar::{self, Day};
    if !calendar::allowed(p) {
        return Vec::new();
    }
    let from = Day::local(now(), plenty_shell::zone::PhoneZone::new(p).offset(now()));
    let to = Day::from_number(from.number() + 400);
    calendar::days_with_events(p, cal, from, to)
        .into_iter()
        .filter_map(|d| {
            Some((
                i16::try_from(d.year).ok()?,
                i8::try_from(d.month).ok()?,
                i8::try_from(d.day).ok()?,
            ))
        })
        .collect()
}

fn show_note(p: &ShellPhone, n: &Note) {
    let _ = plenty_shell::notify::show_notice(
        p,
        &plenty_shell::notify::Notice {
            id: n.id,
            channel: n.channel.clone(),
            title: n.title.clone(),
            text: n.text.clone(),
            actions: n.actions.clone(),
            ongoing: n.ongoing,
            clock: n.clock,
            open: n.open.clone(),
            timeout_ms: n.timeout_ms,
            full_screen: n.full_screen,
            silent: n.silent,
        },
    );
}

fn cal_event(e: plenty_shell::calendar::Event) -> CalEvent {
    CalEvent {
        id: e.id,
        title: e.title,
        begin: e.begin,
        end: e.end,
        all_day: e.all_day,
    }
}

/// Reads aloud with the chosen voice, or the most natural one for the phone's language (0.20.4's choice). Asking
/// for the voices waits for the speech engine: never on the screen's or Android's main thread (the read-out runs as
/// a background job).
fn speak(p: &ShellPhone, lines: &[String], voice: &str, speed: f32) {
    use plenty_shell::speech;
    let voices = speech::voices(p);
    let language = format!(
        "en-{}",
        plenty_shell::phone::country(p).unwrap_or_else(|| "AU".into())
    );
    let name = speech::best_voice(&voices, voice, &language)
        .map(|v| v.name.clone())
        .unwrap_or_default();
    let _ = speech::speak(
        p,
        &speech::Reading {
            lines: lines.to_vec(),
            voice: name,
            speed,
            pause_ms: 350,
            channel: "readout".into(),
            title: clock_logic::w("clk_readout"),
            stop: clock_logic::w("clk_readout_stop"),
        },
    );
}

fn widgets_changed(p: &ShellPhone, tile: &str) {
    let _ = plenty_shell::widget::refresh(p, crate::widgets::CLOCK_WIDGET);
    let _ = plenty_shell::widget::refresh(p, crate::widgets::WORLD_WIDGET);
    let _ = plenty_shell::widget::set_tile(p, tile);
}

macro_rules! shell_phone {
    ($t:ty, $p:ident) => {
        impl Phone for $t {
            fn now(&self) -> i64 {
                now()
            }
            fn zone(&self) -> String {
                zone_of(self.$p())
            }
            fn plan(&self, rings: &[Ring]) -> Result<(), String> {
                plenty_shell::alarm::plan(self.$p(), rings)
            }
            fn device_read(&self, name: &str) -> Option<Vec<u8>> {
                plenty_shell::device::read(self.$p(), name)
            }
            fn device_write(&self, name: &str, bytes: &[u8]) -> Result<(), String> {
                plenty_shell::device::write(self.$p(), name, bytes)
            }
            fn unlocked(&self) -> bool {
                plenty_shell::device::unlocked(self.$p())
            }
            fn make_channel(&self, ch: &Channel) {
                make_channel(self.$p(), ch);
            }
            fn notify(&self, n: &Note) {
                show_note(self.$p(), n);
            }
            fn plan_due(&self, dues: &[Due]) -> Result<(), String> {
                plenty_shell::alarm::plan_due(self.$p(), dues)
            }
            fn ring_now(&self, ring: &Ring) {
                let _ = plenty_shell::ring::start(self.$p(), ring);
            }
            fn ringing(&self) -> Option<String> {
                plenty_shell::ring::ringing(self.$p())
            }
            fn beeps_start(&self, beeps: &Beeps) {
                let _ = plenty_shell::beeps::start(self.$p(), beeps);
            }
            fn beeps_stop(&self) {
                let _ = plenty_shell::beeps::stop(self.$p());
            }
            fn speak(&self, lines: &[String], voice: &str, speed: f32) {
                speak(self.$p(), lines, voice, speed);
            }
            fn stop_speaking(&self) {
                let _ = plenty_shell::speech::stop(self.$p());
            }
            fn calendar_allowed(&self) -> bool {
                plenty_shell::calendar::allowed(self.$p())
            }
            fn events(&self, from: i64, to: i64) -> Vec<CalEvent> {
                plenty_shell::calendar::events(self.$p(), from, to, None)
                    .into_iter()
                    .map(cal_event)
                    .collect()
            }
            fn next_event(&self) -> Option<CalEvent> {
                plenty_shell::calendar::next(self.$p(), now()).map(cal_event)
            }
            fn read_shared(&self, address: &str) -> Option<Rows> {
                plenty_shell::family::read_shared(self.$p(), address, 50)
            }
            fn fetch(&self, url: &str) -> Result<Vec<u8>, String> {
                plenty_sync::http::fetch(url, 512 * 1024)
            }
            fn run_soon(&self, job: &str, seconds: i64) {
                let _ = plenty_shell::background::schedule(
                    self.$p(),
                    job,
                    plenty_shell::background::When::Once(seconds.max(0)),
                    true,
                );
            }
            fn device_dir(&self) -> Option<std::path::PathBuf> {
                plenty_shell::device::dir(self.$p())
            }
            fn since_boot_ms(&self) -> i64 {
                plenty_shell::phone::since_boot_ms(self.$p())
            }
            fn run_job(&self, job: &str) {
                let network = job == clock_logic::readout::WEATHER_JOB
                    || job.starts_with(clock_logic::ha::JOB);
                let _ = plenty_shell::background::schedule(
                    self.$p(),
                    job,
                    plenty_shell::background::When::Once(0),
                    network,
                );
            }
            fn widgets_changed(&self, tile: &str) {
                widgets_changed(self.$p(), tile);
            }
            fn debug_build(&self) -> bool {
                plenty_shell::phone::package(self.$p()).is_some_and(|p| p.ends_with(".debug"))
            }
            fn cancel_note(&self, id: i32) {
                let _ = plenty_shell::notify::cancel(self.$p(), id);
            }
            fn stop_ringing(&self) {
                let _ = plenty_shell::ring::stop(self.$p());
            }
            fn step_alarm_volume(&self, up: bool) {
                plenty_shell::notify::step_alarm_volume(self.$p(), up);
            }
            fn other_sync_soon(&self) {
                if let Some(keep) = sync_keep(self.$p()) {
                    crate::othersync::soon(self, &keep);
                }
            }
            fn notifications_allowed(&self) -> bool {
                plenty_shell::notify::allowed(self.$p())
            }
            fn channel_blocked(&self, ch: &str) -> bool {
                plenty_shell::notify::channel_blocked(self.$p(), ch)
            }
            fn exact_allowed(&self) -> bool {
                plenty_shell::alarm::exact_allowed(self.$p())
            }
            fn full_screen_allowed(&self) -> bool {
                plenty_shell::ring::full_screen_allowed(self.$p())
            }
            fn alarm_volume(&self) -> (i32, i32) {
                plenty_shell::notify::alarm_volume(self.$p())
            }
            fn battery_restricted(&self) -> bool {
                plenty_shell::notify::battery_restricted(self.$p())
            }
            fn ask(&self, permission: &str) {
                let p = match permission {
                    "notifications" => plenty_shell::permission::NOTIFICATIONS,
                    "calendar" => plenty_shell::calendar::PERMISSION,
                    _ => return,
                };
                let _ = plenty_shell::permission::ask(self.$p(), &[p]);
            }
            fn open_page(&self, page: &str) {
                let _ = plenty_shell::files::open_system(self.$p(), page);
            }
            fn holidays(&self, cal: i64) -> Vec<(i16, i8, i8)> {
                holidays(self.$p(), cal)
            }
            fn log(&self, line: &str) {
                self.$p().log(line);
            }
        }
    };
}

impl Android {
    fn p(&self) -> &ShellPhone {
        self.0
    }
}

shell_phone!(Android, p);

/// The phone the alarm hook is handed (the app may not be open).
struct Hook<'a>(&'a ShellPhone);

impl Hook<'_> {
    fn p(&self) -> &ShellPhone {
        self.0
    }
}

shell_phone!(Hook<'_>, p);

impl crate::AppPhone for Android {
    fn join_host(
        &self,
        app: &str,
        joined: Box<dyn Fn() -> bool>,
        join: Box<dyn Fn(plenty_sync::link::JoinLink, bool) -> Result<(), String>>,
        syncs: Vec<String>,
    ) -> Option<std::rc::Rc<dyn plenty_ui::join_start::Host>> {
        let host = plenty_shell::join::ShellJoin::new(self.0, app, joined, join)
            .with_syncs(syncs);
        Some(std::rc::Rc::new(host))
    }
    fn genuine(&self) -> Option<bool> {
        plenty_shell::privacy_round::genuine(self.0)
    }
    fn open_link(&self, url: &str) {
        let _ = plenty_shell::files::open_link(self.0, url);
    }
    fn open_system(&self, page: &str) {
        let _ = plenty_shell::files::open_system(self.0, page);
    }
    fn secure_screen(&self, on: bool) {
        let _ = plenty_shell::files::secure_screen(self.0, on);
    }
    fn watch_screenshots(&self) {
        let _ = plenty_shell::files::watch_screenshots(self.0);
    }
    fn screenshot_tried(&self) -> bool {
        plenty_shell::files::screenshot_tried(self.0)
    }
    fn can_notice_screenshots(&self) -> bool {
        plenty_shell::files::can_notice_screenshots(self.0)
    }
    fn country(&self) -> String {
        plenty_shell::phone::country(self.0).unwrap_or_else(|| "AU".into())
    }
    fn phone_24(&self) -> Option<bool> {
        Some(plenty_shell::phone::uses_24_hour(self.0))
    }
    fn first_day(&self, country: Option<&str>) -> Option<i32> {
        plenty_shell::phone::first_day(self.0, country)
    }
    fn android(&self) -> String {
        format!("API {}", plenty_shell::phone::sdk(self.0))
    }
    fn copy(&self, text: &str) {
        let _ = plenty_shell::files::copy_text(self.0, "Plenty Clock", text);
    }
    fn music_can_wake(&self) -> bool {
        plenty_shell::apps::can_answer(
            self.0,
            plenty_shell::alarm::MUSIC_PACKAGE,
            plenty_shell::alarm::MUSIC_PICK,
        )
    }
    fn pick_music(&self, then: Box<dyn FnOnce(Option<(String, String)>) + Send>) {
        let what = plenty_shell::files::Pick::Family {
            package: plenty_shell::alarm::MUSIC_PACKAGE.into(),
            action: plenty_shell::alarm::MUSIC_PICK.into(),
            extras: vec![],
        };
        let _ = plenty_shell::files::pick(self.0, &what, move |got| {
            let answer = plenty_shell::apps::answer(got.as_deref());
            then(answer.and_then(|a| {
                let play = a.get("play")?.trim().to_string();
                (!play.is_empty()).then(|| (play, a.get("name").cloned().unwrap_or_default()))
            }));
        });
    }
    fn hand_over(&self) {
        let _ = plenty_shell::ring::hand_over(self.0);
    }
    fn pick_sound(&self, file: bool, current: Option<String>, then: crate::Picked) {
        let r = if file {
            plenty_shell::sound::pick_sound_file(self.0, then)
        } else {
            plenty_shell::sound::pick_sound(
                self.0,
                plenty_shell::sound::SoundKind::Alarm,
                current.as_deref(),
                then,
            )
        };
        if r.is_err() {
            self.0.log("sound: no picker");
        }
    }
    fn over_lock(&self, on: bool) {
        let _ = plenty_shell::screen::over_lock(self.0, on);
    }
    fn keep_on(&self, on: bool) {
        let _ = plenty_shell::screen::keep_on(self.0, on);
    }
    fn bars(&self, hidden: bool) {
        let _ = plenty_shell::screen::bars(self.0, hidden);
    }
    fn brightness(&self, level: Option<f32>) {
        let _ = plenty_shell::screen::brightness(self.0, level);
    }
    fn share_text(&self, title: &str, words: &str) {
        let _ = plenty_shell::files::share_text(self.0, title, words);
    }
    fn save_file(&self, name: &str, kind: &str, bytes: Vec<u8>) {
        let p = self.0;
        let r = plenty_shell::files::pick(
            p,
            &plenty_shell::files::Pick::Create(kind.into(), name.into()),
            move |got| {
                if let Some(address) = got {
                    if plenty_shell::files::write(p, &address, &bytes).is_err() {
                        p.log("file: not written");
                    }
                }
            },
        );
        if r.is_err() {
            p.log("file: no picker");
        }
    }
    fn voices(&self, then: crate::Voices) {
        let p = self.0;
        std::thread::spawn(move || {
            let mut list: Vec<plenty_shell::speech::Voice> = plenty_shell::speech::voices(p)
                .into_iter()
                .filter(|v| v.locale.to_lowercase().starts_with("en"))
                .collect();
            list.sort_by(|a, b| b.quality.cmp(&a.quality).then(a.name.cmp(&b.name)));
            then(
                list.into_iter()
                    .map(|v| {
                        let quality = clock_logic::w(if v.quality >= 400 {
                            "clk_voice_natural"
                        } else if v.quality >= 300 {
                            "clk_voice_good"
                        } else {
                            "clk_voice_basic"
                        });
                        let mut words = format!("{} · {}", v.locale, quality);
                        if v.network {
                            words.push_str(&format!(" · {}", clock_logic::w("clk_voice_online")));
                        }
                        (v.name, words)
                    })
                    .collect(),
            );
        });
    }
    fn set_shortcuts(&self, list: &[(String, String, String, String)]) {
        let l: Vec<(&str, &str, &str, &str)> = list
            .iter()
            .map(|(a, b, c, d)| (a.as_str(), b.as_str(), c.as_str(), d.as_str()))
            .collect();
        let _ = plenty_shell::widget::set_shortcuts(self.0, &l);
    }
    fn open_event(&self, id: i64) {
        let _ = plenty_shell::files::open_link(
            self.0,
            &format!("content://com.android.calendar/events/{id}"),
        );
    }
    fn calendars(&self) -> Vec<(i64, String)> {
        plenty_shell::calendar::calendars(self.0)
            .into_iter()
            .map(|c| (c.id, c.name))
            .collect()
    }
    fn client(&self, store: std::sync::Arc<plenty_store::Store>) -> Option<plenty_sync::Client> {
        make_client(self.0, store)
    }
    fn joined_here(&self) -> Option<(String, plenty_sync::family::Status)> {
        plenty_shell::family::joined_here(self.0)
    }
    fn app_label(&self, pkg: &str) -> Option<String> {
        plenty_shell::family::app_label(self.0, pkg)
    }
    fn family_code(&self, pkg: &str) -> Result<plenty_sync::link::JoinLink, String> {
        let answer = plenty_shell::family::ask(self.0, pkg, "code", None, None);
        plenty_sync::family::code_from(answer.as_ref())
    }
    fn device_name(&self) -> String {
        plenty_shell::phone::device_name(self.0)
    }
    fn run_every(&self, job: &str, minutes: i64) {
        let _ = plenty_shell::background::schedule(
            self.0,
            job,
            plenty_shell::background::When::Every(minutes.max(15)),
            true,
        );
    }
    fn sync_keep(&self) -> Option<std::sync::Arc<plenty_sync::phone::keep::Keep>> {
        sync_keep(self.0)
    }
    fn other_sync(
        &self,
        listen_ms: i64,
        manual: bool,
        then: Box<dyn FnOnce(plenty_sync::phone::runner::Ran) + Send>,
    ) {
        let p = self.0;
        std::thread::spawn(move || then(other_sync_here(p, listen_ms, manual)));
    }
    fn pair(
        &self,
        scanned: Option<String>,
        show: Box<dyn Fn(String) + Send + Sync>,
        check: Box<dyn Fn(String, String) -> bool + Send + Sync>,
        stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
        then: Box<dyn FnOnce(Result<String, plenty_sync::phone::runner::PairProblem>) + Send>,
    ) {
        use plenty_sync::phone::runner::{pair_scan, pair_show, PairProblem};
        let p = self.0;
        std::thread::spawn(move || {
            let (Some(keep), Ok(wifi)) = (sync_keep(p), plenty_shell::nearby::Wifi::new(p)) else {
                then(Err(PairProblem::NoWifi));
                return;
            };
            let name = plenty_shell::phone::device_name(p);
            let ask = |n: &str, c: &str| check(n.to_string(), c.to_string());
            let r = match scanned {
                Some(text) => pair_scan(&keep, APP, &name, &wifi, &text, &ask, &now),
                None => pair_show(
                    &keep,
                    APP,
                    &name,
                    &wifi,
                    &|l| show(l.to_string()),
                    &ask,
                    &stop,
                    &now,
                ),
            };
            if r.is_ok() {
                p.log("other sync: paired");
            }
            then(r);
        });
    }
    fn pair_offers(
        &self,
        mine: Vec<String>,
        then: Box<dyn FnOnce(Vec<plenty_sync::family::PairOffer>) + Send>,
    ) {
        let p = self.0;
        std::thread::spawn(move || then(plenty_shell::family::pair_offers(p, &mine)));
    }
    fn pair_used_by(&self, id: String, then: Box<dyn FnOnce(Vec<String>) + Send>) {
        let p = self.0;
        std::thread::spawn(move || then(plenty_shell::family::pair_used_by(p, &id)));
    }
    fn unpair_everywhere(&self, id: String) {
        let p = self.0;
        std::thread::spawn(move || plenty_shell::family::unpair_everywhere(p, &id));
    }
    fn stop_folder(&self) {
        if let Some(keep) = sync_keep(self.0) {
            let tree = keep.status().folder;
            let folder = tree
                .as_deref()
                .map(|t| plenty_shell::files::TreeFolder::new(self.0, t));
            plenty_sync::phone::runner::stop_folder(
                &keep,
                APP,
                folder
                    .as_ref()
                    .map(|f| f as &dyn plenty_sync::phone::folder::Folder),
            );
        }
    }
    fn scan_code(&self, prompt: &str, then: Box<dyn FnOnce(Option<String>) + Send>) {
        let _ = plenty_shell::files::pick(
            self.0,
            &plenty_shell::files::Pick::Code(prompt.into()),
            then,
        );
    }
    fn paste(&self) -> Option<String> {
        plenty_shell::files::paste_text(self.0)
    }
    fn open_file(&self, then: Box<dyn FnOnce(Option<Vec<u8>>) + Send>) {
        let phone = self.0;
        let pick = plenty_shell::files::Pick::Open("*/*".into());
        let _ = plenty_shell::files::pick(phone, &pick, move |got| {
            then(got.and_then(|address| plenty_shell::files::read(phone, &address).ok()));
        });
    }
    fn share_file(&self, name: &str, bytes: &[u8]) -> Result<(), String> {
        let path = plenty_shell::files::shared_file(self.0, name)
            .ok_or_else(|| plenty_ui::words::word("plenty_move_failed").to_string())?;
        std::fs::write(&path, bytes)
            .map_err(|_| plenty_ui::words::word("plenty_move_failed").to_string())?;
        plenty_shell::files::share_file(self.0, &path, "application/octet-stream", "Plenty Clock")
    }
    fn pick_folder(&self, then: Box<dyn FnOnce(Option<String>) + Send>) {
        let _ = plenty_shell::files::pick(self.0, &plenty_shell::files::Pick::Folder, then);
    }
    fn backup(
        &self,
        tree: &str,
        export: &[u8],
        name: &str,
        local: &str,
        keep: usize,
    ) -> Result<String, String> {
        backup_into(self.0, tree, export, name, local, keep)
    }
    fn has_backup_password(&self) -> bool {
        plenty_shell::secret::has_backup_password(self.0)
    }
    fn set_backup_password(&self, password: Option<&str>) -> Result<(), String> {
        plenty_shell::secret::set_backup_password(self.0, password)
    }
    fn backup_password(&self) -> Option<String> {
        plenty_shell::secret::backup_password(self.0)
    }
    fn nearby(&self) -> Option<(String, String)> {
        let host = plenty_shell::net::local_address(self.0)?.to_string();
        Some((host, plenty_shell::phone::package(self.0)?))
    }
    fn ha_token(&self) -> Option<String> {
        HA_TOKEN.get(self.0).filter(|t| !t.trim().is_empty())
    }
    fn set_ha_token(&self, token: Option<&str>) -> Result<(), String> {
        HA_TOKEN.set(self.0, token)
    }
    fn ask_fingerprint(&self, then: Box<dyn FnOnce(i32) + Send>) {
        let title = plenty_ui::words::word("plenty_core_lock_fingerprint").to_string();
        let cancel = plenty_ui::words::word("cancel").to_string();
        let _ = plenty_shell::biometric::ask(self.0, &title, &cancel, move |a| {
            then(match a {
                plenty_shell::biometric::Answer::Yes => 1,
                plenty_shell::biometric::Answer::No => 0,
                plenty_shell::biometric::Answer::NotHere => -1,
            });
        });
    }
}

/// A button on one of Clock's notifications.
fn notification_hook(action: &str, _note: i32, phone: &ShellPhone) {
    let files = phone.files();
    crate::notification_action(&Hook(phone), files.as_deref(), action);
}

/// Clock's background jobs (the read-out and its weather, Plenty Connect's sync, Home Assistant, backups).
fn background_hook(job: &str, phone: &ShellPhone) -> bool {
    let files = phone.files();
    // offline mode, the proxy and What this app sent hold for a job run without the app open too
    plenty_shell::privacy_round::start(files.clone(), crate::privacy_pieces());
    let _ = plenty_shell::privacy_round::apply(&crate::load_saved(files.as_deref()).shared);
    if job == clock_logic::othersync::JOB || job == clock_logic::othersync::JOB_SOON {
        let quick = job == clock_logic::othersync::JOB_SOON;
        let listen = if quick {
            plenty_sync::phone::runner::QUICK_MS
        } else {
            plenty_sync::phone::runner::BACKGROUND_MS
        };
        let ran = other_sync_here(phone, listen, false);
        // the next round at the next whole interval, on every paired phone alike
        if !quick {
            if let (Some(keep), Some(store)) = (
                sync_keep(phone),
                files
                    .as_deref()
                    .and_then(|f| plenty_store::Store::open(f).ok()),
            ) {
                crate::othersync::schedule(&Hook(phone), &keep, clock_logic::sync::minutes(&store));
            }
        }
        return ran.problem.is_none();
    }
    let needs_net = job == clock_logic::sync::JOB
        || job == clock_logic::sync::JOB_EVERY
        || job == crate::phase3::BACKUP_JOB
        || job.starts_with(clock_logic::ha::JOB);
    if !needs_net {
        return crate::background_job(&Hook(phone), files.as_deref(), job, None);
    }
    let client = files
        .as_deref()
        .and_then(|f| plenty_store::Store::open(f).ok())
        .and_then(|s| make_client(phone, std::sync::Arc::new(s)));
    let folder = |t: &str, e: &[u8], n: &str, l: &str, k: usize| backup_into(phone, t, e, n, l, k);
    let jobs = crate::Jobs {
        client,
        ha_token: if job.starts_with(clock_logic::ha::JOB) {
            HA_TOKEN.get(phone)
        } else {
            None
        },
        device: plenty_shell::phone::device_name(phone),
        folder: &folder,
        password: if job == crate::phase3::BACKUP_JOB {
            plenty_shell::secret::backup_password(phone)
        } else {
            None
        },
    };
    crate::background_job(&Hook(phone), files.as_deref(), job, Some(&jobs))
}

/// Clock's family door, for the other Plenty apps on the phone (Welcome back and Use Plenty Connect? in them, a
/// sync asked from Plenty Connect), with the app closed too.
struct ClockDoor<'a> {
    phone: &'a ShellPhone,
    client: plenty_sync::Client,
    store: std::sync::Arc<plenty_store::Store>,
}

impl plenty_sync::family::Door for ClockDoor<'_> {
    fn status(&self) -> plenty_sync::family::Status {
        let c = &self.client;
        plenty_sync::family::Status {
            joined: c.is_joined(),
            server: c.server_id(),
            house: c.server_name(),
            person: c.person_name(),
            device: c.device_name(),
            last_sync: clock_logic::sync::last(&self.store),
            problem: clock_logic::sync::problem(&self.store),
            can: Vec::new(),
            group: plenty_shell::phone::group(self.phone),
        }
    }
    fn can_sync_now(&self) -> bool {
        true
    }
    fn sync(&self, resync: bool) {
        if resync {
            let _ = plenty_model::source::Ledger::remove(
                self.store.as_ref(),
                clock_logic::takeover::keys::PULL,
            );
        }
        let _ = plenty_shell::background::schedule(
            self.phone,
            clock_logic::sync::JOB,
            plenty_shell::background::When::Once(0),
            true,
        );
    }
    fn code(&self, app: &str) -> Result<Option<String>, String> {
        self.client
            .join_codes(&[app])
            .map(|codes| codes.into_iter().find(|(a, _)| a == app).map(|(_, l)| l))
            .map_err(|e| e.message)
    }
    fn join(
        &self,
        link: &plenty_sync::link::JoinLink,
        device: &str,
        interval: Option<i32>,
    ) -> Result<(), String> {
        let device: String = device.chars().take(60).collect();
        self.client
            .join(link, &device, None)
            .map_err(|e| e.message)?;
        if let Some(m) = interval {
            clock_logic::sync::set_minutes(&self.store, i64::from(m));
        }
        let minutes = clock_logic::sync::minutes(&self.store);
        let _ = plenty_shell::background::schedule(
            self.phone,
            clock_logic::sync::JOB_EVERY,
            plenty_shell::background::When::Every(minutes),
            true,
        );
        self.sync(false);
        Ok(())
    }
    fn leave(&self) {
        if self.client.leave(false).is_ok() {
            clock_logic::sync::forget_server(&self.store);
        }
    }
    fn interval(&self, minutes: i32) {
        clock_logic::sync::set_minutes(&self.store, i64::from(minutes));
    }
    fn pairings(&self) -> Vec<plenty_sync::family::Pairing> {
        sync_keep(self.phone)
            .map(|k| plenty_sync::phone::runner::pairings(&k, now()))
            .unwrap_or_default()
    }
    fn unpair(&self, id: &str) -> bool {
        sync_keep(self.phone)
            .and_then(|k| k.remove_pair(id, true, now()))
            .is_some()
    }
}

fn door(phone: &ShellPhone) -> Option<Box<dyn plenty_sync::family::Door + '_>> {
    let files = phone.files()?;
    let store = std::sync::Arc::new(plenty_store::Store::open(&files).ok()?);
    let client = make_client(phone, store.clone())?;
    Some(Box::new(ClockDoor {
        phone,
        client,
        store,
    }))
}

/// Clock's two widgets.
fn widget_hook(
    widget: i32,
    _tap: Option<&str>,
    phone: &ShellPhone,
) -> Option<plenty_shell::widget::WidgetView> {
    let provider = plenty_shell::widget::provider_of(phone, widget).unwrap_or_default();
    let files = phone.files();
    crate::widgets::view(&Hook(phone), files.as_deref(), &provider)
}

/// The shell's alarm, ringing and speech events, with the app open or not, before the first unlock too.
fn alarm_hook(event: &plenty_shell::alarm::Event, phone: &ShellPhone) {
    let files = phone.files();
    crate::alarm_event(&Hook(phone), files.as_deref(), event);
}

// The name android-activity's NativeActivity looks for (reviewed: it only starts the app).
#[allow(unsafe_code)]
#[no_mangle]
fn android_main(app: slint::android::AndroidApp) {
    let app2 = app.clone();
    // Android's Stop, Start and Resume: App lock's clock, the warning card checked again on return
    let listened = slint::android::init_with_event_listener(app, |e| {
        use slint::android::android_activity::{MainEvent, PollEvent};
        match e {
            PollEvent::Main(MainEvent::Stop) => crate::lifecycle(false),
            PollEvent::Main(MainEvent::Start) | PollEvent::Main(MainEvent::Resume { .. }) => {
                crate::lifecycle(true)
            }
            _ => {}
        }
    });
    if listened.is_err() {
        return;
    }
    // the process's phone, given this screen's handle (Android may start the screen again in the same process)
    let Ok(phone) = ShellPhone::kept(&app2) else {
        return;
    };
    let files = phone.files();
    // 0.20.4's pinned shortcuts said where with "do"
    let opened = plenty_shell::widget::opened_at(phone, &["do"]);
    if let Ok(w) = ClockWindow::new() {
        crate::run(&w, files, Rc::new(Android(phone)), opened);
        let _ = slint::ComponentHandle::run(&w);
    }
}

plenty_shell::app_hooks! {
    background: background_hook,
    door: door,
    notification: notification_hook,
    widget: widget_hook,
    alarm: alarm_hook,
}
