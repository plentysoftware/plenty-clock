//! On Android: the app's start, the shell's hooks (the alarm hook among them), and the phone's side of
//! [`clock_logic::phone::Phone`] and [`crate::AppPhone`], all through Plenty Core's shell.

use std::rc::Rc;

use clock_logic::phone::{Channel, Note, Phone};
use plenty_shell::alarm::Ring;
use plenty_shell::phone::Phone as ShellPhone;
use plenty_sync::calendar_bridge::Zone;

use crate::ClockWindow;

/// The shell's phone, as Clock's logic and screens ask of it.
struct Android(&'static ShellPhone);

fn now() -> i64 {
    crate::now_ms()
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
                let _ = plenty_shell::notify::show(
                    self.$p(),
                    &plenty_shell::notify::Note {
                        id: n.id,
                        channel: n.channel.clone(),
                        title: n.title.clone(),
                        text: n.text.clone(),
                        actions: vec![],
                    },
                );
            }
            fn cancel_note(&self, id: i32) {
                let _ = plenty_shell::notify::cancel(self.$p(), id);
            }
            fn stop_ringing(&self) {
                let _ = plenty_shell::ring::stop(self.$p());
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
    fn android(&self) -> String {
        format!("API {}", plenty_shell::phone::sdk(self.0))
    }
    fn copy(&self, text: &str) {
        let _ = plenty_shell::files::copy_text(self.0, "Plenty Clock", text);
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
    fn calendar_allowed(&self) -> bool {
        plenty_shell::calendar::allowed(self.0)
    }
    fn calendars(&self) -> Vec<(i64, String)> {
        plenty_shell::calendar::calendars(self.0)
            .into_iter()
            .map(|c| (c.id, c.name))
            .collect()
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
    let opened = plenty_shell::widget::opened_at(phone, &[]);
    if let Ok(w) = ClockWindow::new() {
        crate::run(&w, files, Rc::new(Android(phone)), opened);
        let _ = slint::ComponentHandle::run(&w);
    }
}

plenty_shell::app_hooks! {
    background: plenty_shell::defaults::background,
    door: plenty_shell::defaults::door,
    notification: plenty_shell::defaults::notification,
    alarm: alarm_hook,
}
