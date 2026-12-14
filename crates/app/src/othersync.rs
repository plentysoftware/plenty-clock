//! Settings › Other ways to sync (0.20.4's): Sync with another device (pairing by QR code, the paired phones,
//! pairings from Clock's sister apps, Sync now, Unpair) and Sync through a folder (choose it, how its files are
//! locked, Sync now, Stop), on Plenty Core's runner (`plenty_sync::phone::runner`). Clock's records are
//! `clock_logic::othersync`'s, with the four "What this app sends" switches honoured; the phone's side (the
//! Keystore, the Wi-Fi, the folder) is the shell's, through [`AppPhone`].

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use clock_logic::keep::{Clock, COLLECTION};
use clock_logic::othersync::{ClockRecords, APP, JOB, JOB_SOON};
use clock_logic::phone::Phone;
use clock_logic::{fill, sync, w};
use plenty_sync::family::PairOffer;
use plenty_sync::phone::folder::Folder;
use plenty_sync::phone::keep::{Keep, Lock};
use plenty_sync::phone::runner::{self, App, Nearby, PairProblem, Ran};
use plenty_ui::settings::{self, ids, Page, Row, Section};
use plenty_ui::words::word;
use slint::ComponentHandle;

use crate::phase3::{later, DeviceOnly};
use crate::{confirm, now_ms, say, show_settings, AppPhone, ClockWindow, St};

/// What the pages remember while they're open (the screen's thread only).
#[derive(Default)]
struct Here {
    /// Stops the code being shown.
    pair_stop: Option<Arc<AtomicBool>>,
    /// The person's answer to "Check the code".
    pair_answer: Option<std::sync::mpsc::Sender<bool>>,
    /// Pairings in Clock's sister apps, and when they were looked up.
    offers: Vec<(PairOffer, String)>,
    offers_at: i64,
    looking: bool,
    /// The pair being unpaired.
    unpairing: Option<String>,
    /// A sync started from a page is running.
    running: bool,
}

thread_local! {
    static HERE: RefCell<Here> = RefCell::new(Here::default());
}

fn here<R>(f: impl FnOnce(&mut Here) -> R) -> R {
    HERE.with(|h| f(&mut h.borrow_mut()))
}

/// Problems pairing, in words.
pub(crate) fn problem_words(p: &PairProblem) -> String {
    match p {
        PairProblem::NoWifi => w("plenty_sync_no_wifi"),
        PairProblem::NotACode => w("plenty_sync_not_a_code"),
        PairProblem::OtherApp(a) => fill("plenty_sync_other_app", &[a]),
        PairProblem::CantConnect => w("plenty_sync_cant_connect"),
        PairProblem::Itself => w("plenty_sync_itself"),
        PairProblem::NotPaired | PairProblem::Stopped => w("plenty_sync_not_paired"),
    }
}

// ---------------------------------------------------------------- one sync

/// One sync with your other phones and the folder, for a background job or Sync now (away from the screen): Clock's
/// records with the four switches, then, if anything changed here, doubles made one and every ring planned again.
#[allow(clippy::too_many_arguments)]
pub(crate) fn run_here<'f>(
    phone: &dyn Phone,
    files: Option<&Path>,
    keep: &Keep,
    nearby: &dyn Nearby,
    open_folder: &dyn Fn(&str) -> Option<Box<dyn Folder + 'f>>,
    backup_password: &dyn Fn() -> Option<String>,
    name: &str,
    listen_ms: i64,
    manual: bool,
) -> Ran {
    let mut clock = Clock::open(phone, files);
    let Some(store) = clock.store() else {
        return Ran::default();
    };
    let dev = DeviceOnly {
        dir: phone.device_dir(),
    };
    let settings = || clock_logic::keep::load_settings(&dev).snapshot();
    let apply = |m: &serde_json::Map<String, serde_json::Value>| {
        let mut s = clock_logic::keep::load_settings(&dev);
        s.apply(m);
        clock_logic::keep::save_settings(&dev, &s);
    };
    let now = now_ms;
    let records = ClockRecords {
        store: &store,
        sends: sync::sends(&store),
        settings: &settings,
        apply: &apply,
        now: &now,
    };
    let app = App {
        app: APP,
        name,
        collections: vec![COLLECTION.to_string()],
        store: &records,
        phone: true,
        folder: true,
        files: false,
    };
    let ran = runner::run(
        keep,
        &app,
        nearby,
        open_folder,
        backup_password,
        listen_ms,
        manual,
        &now,
    );
    if ran.changed > 0 {
        // two phones that started with the same saved timers: made one (the same one kept on both)
        sync::remove_doubles(&store, now_ms());
        clock.reload(phone);
        clock_logic::plan::replan(phone, &mut clock);
        crate::hooked();
    }
    phone.log(&format!(
        "other sync: {} changed{}",
        ran.changed,
        if ran.problem.is_some() { ", a problem" } else { "" }
    ));
    ran
}

/// The next background sync, at the next whole interval on the clock (so paired phones meet), if anything is set up.
pub(crate) fn schedule(phone: &dyn Phone, keep: &Keep, minutes: i64) {
    if keep.is_set_up(now_ms()) {
        let ms = runner::delay_to_slot(now_ms(), minutes);
        phone.run_soon(JOB, ms / 1000);
    }
}

/// A short round a few seconds after a change here, if anything is set up.
pub(crate) fn soon(phone: &dyn Phone, keep: &Keep) {
    if keep.is_set_up(now_ms()) {
        phone.run_soon(JOB_SOON, 10);
    }
}

// ---------------------------------------------------------------- pages

fn status_of(st: &St, phone: &dyn AppPhone) -> Option<settings::OtherSync> {
    let keep = phone.sync_keep()?;
    let now = now_ms();
    let s = keep.status();
    let paired = keep
        .pairs(now)
        .into_iter()
        .map(|p| settings::Paired {
            last: s.pair_sync.get(&p.id).copied().unwrap_or(0),
            problem: s.pair_problem.get(&p.id).cloned(),
            name: p.name,
        })
        .collect();
    let folder_problem = s.folder_problem.clone().or_else(|| {
        (!runner::has_password(&keep, phone.has_backup_password()))
            .then(|| w("plenty_sync_no_backup_password"))
    });
    Some(settings::OtherSync {
        app: w("app_name"),
        phone: true,
        folder: true,
        paired,
        running: here(|h| h.running) || runner::running(&keep),
        folder_name: s
            .folder
            .as_deref()
            .map(|t| s.folder_name.clone().unwrap_or_else(|| crate::phase3::folder_name(t))),
        lock: keep.lock().name().into(),
        folder_last: s.folder_sync,
        folder_problem,
        every: st.clock.store().map(|s| sync::minutes(&s)).unwrap_or(sync::EVERY),
        now,
    })
}

/// Other ways to sync's pages, or None.
pub(crate) fn page(st: &St, phone: &dyn AppPhone, id: &str) -> Option<Page> {
    let o = status_of(st, phone)?;
    match id {
        ids::OTHER_SYNC => Some(settings::other_sync(&o)),
        settings::PHONE => {
            let mut p = settings::phone_sync(&o);
            let offers = here(|h| h.offers.clone());
            if !offers.is_empty() {
                let rows = offers
                    .iter()
                    .map(|(o, app)| Row::Action {
                        title: if o.pairing.name.is_empty() {
                            "?".into()
                        } else {
                            o.pairing.name.clone()
                        },
                        info: Some(fill("plenty_sync_offer_info", &[app])),
                        id: "use_offer",
                        value: Some(w("plenty_sync_offer_use")),
                        danger: false,
                        icon: None,
                    })
                    .collect();
                // after the paired phones
                let at = p.sections.len().min(2);
                p.sections.insert(
                    at,
                    Section {
                        label: Some(w("plenty_sync_offers")),
                        rows,
                    },
                );
            }
            Some(p)
        }
        settings::FOLDER => Some(settings::folder_sync(&o)),
        "pair" => Some(settings::pair_page(&w("app_name"))),
        _ => None,
    }
}

/// Opening the phone page: looks up the sister apps' pairings (away from the screen) when older than a few seconds.
fn look_for_offers(win: &ClockWindow, phone: &dyn AppPhone) {
    let Some(keep) = phone.sync_keep() else {
        return;
    };
    let fresh = here(|h| h.looking || now_ms() - h.offers_at < 5_000);
    if fresh {
        return;
    }
    here(|h| h.looking = true);
    let mine: Vec<String> = keep
        .pairs(now_ms())
        .into_iter()
        .chain(keep.unpaired(now_ms()))
        .map(|p| p.id)
        .collect();
    let wk = win.as_weak();
    phone.pair_offers(
        mine,
        Box::new(move |found| {
            later(wk, move |win, st, phone| {
                let named: Vec<(PairOffer, String)> = found
                    .into_iter()
                    .map(|o| {
                        let app = phone.app_label(&o.from).unwrap_or_else(|| o.from.clone());
                        (o, app)
                    })
                    .collect();
                let changed = here(|h| {
                    let before: Vec<String> = h.offers.iter().map(|(o, _)| o.pairing.id.clone()).collect();
                    let after: Vec<String> = named.iter().map(|(o, _)| o.pairing.id.clone()).collect();
                    h.offers = named;
                    h.offers_at = now_ms();
                    h.looking = false;
                    before != after
                });
                if changed {
                    show_settings(win, &st.borrow(), phone);
                }
            });
        }),
    );
}

fn open(win: &ClockWindow, st: &Rc<RefCell<St>>, phone: &dyn AppPhone, page: &str) {
    st.borrow_mut().nav.open(page);
    if page == settings::PHONE {
        look_for_offers(win, phone);
    }
    show_settings(win, &st.borrow(), phone);
}

// ---------------------------------------------------------------- actions

/// An action on Other ways to sync's pages. True when it was one of these.
pub(crate) fn action(
    win: &ClockWindow,
    st: &Rc<RefCell<St>>,
    phone: &dyn AppPhone,
    id: &str,
) -> bool {
    match id {
        "open_phone" => open(win, st, phone, settings::PHONE),
        "open_folder" => open(win, st, phone, settings::FOLDER),
        "pair" => open(win, st, phone, "pair"),
        "phone_sync_now" | "folder_sync_now" => sync_now(win, st, phone),
        "pair_show" => pair_show(win, phone),
        "pair_scan" => {
            let wk = win.as_weak();
            phone.scan_code(
                word("plenty_sync_scan_prompt"),
                Box::new(move |code| {
                    let Some(code) = code else { return };
                    later(wk, move |win, _st, phone| pair_scan(win, phone, code));
                }),
            );
        }
        "choose_folder" => {
            let wk = win.as_weak();
            phone.pick_folder(Box::new(move |tree| {
                let Some(tree) = tree else { return };
                later(wk, move |win, st, phone| {
                    if let Some(keep) = phone.sync_keep() {
                        let name = crate::phase3::folder_name(&tree);
                        keep.set_folder(Some(&tree), Some(&name));
                        show_settings(win, &st.borrow(), phone);
                        sync_now(win, st, phone);
                    }
                });
            }));
        }
        "folder_lock" => {
            let Some(keep) = phone.sync_keep() else {
                return true;
            };
            let mut s = st.borrow_mut();
            crate::choose(
                win,
                &mut s,
                "folder_lock",
                &w("plenty_sync_lock"),
                vec![
                    ("backup".into(), w("plenty_sync_lock_backup")),
                    ("own".into(), w("plenty_sync_lock_own")),
                    ("none".into(), w("plenty_sync_lock_none")),
                ],
                keep.lock().name(),
            );
        }
        "folder_stop" => {
            let mut s = st.borrow_mut();
            confirm(
                win,
                &mut s,
                "folder_stop",
                &w("plenty_sync_folder_stop"),
                &w("plenty_sync_folder_stop_body"),
                &w("plenty_sync_stop"),
                &w("cancel"),
                true,
            );
        }
        _ => return false,
    }
    true
}

/// A tapped row on the phone page that's one of several of a kind (a paired phone, an offer): its section and row.
pub(crate) fn row_action(
    win: &ClockWindow,
    st: &Rc<RefCell<St>>,
    phone: &dyn AppPhone,
    id: &str,
    row: usize,
) -> bool {
    let Some(keep) = phone.sync_keep() else {
        return false;
    };
    match id {
        "unpair" => {
            let Some(p) = keep.pairs(now_ms()).into_iter().nth(row) else {
                return true;
            };
            here(|h| h.unpairing = Some(p.id.clone()));
            let wk = win.as_weak();
            let name = p.name.clone();
            phone.pair_used_by(
                p.id.clone(),
                Box::new(move |others| {
                    later(wk, move |win, st, _phone| {
                        let mut s = st.borrow_mut();
                        let title = fill("plenty_sync_unpair_title", &[&name]);
                        let body = fill("plenty_sync_unpair_body", &[&name]);
                        if others.is_empty() {
                            confirm(
                                win,
                                &mut s,
                                "unpair_here",
                                &title,
                                &body,
                                &w("plenty_sync_unpair"),
                                &w("cancel"),
                                true,
                            );
                        } else {
                            crate::choose(
                                win,
                                &mut s,
                                "unpair_how",
                                &title,
                                vec![
                                    (
                                        "everywhere".into(),
                                        format!(
                                            "{} ({})",
                                            w("plenty_sync_unpair_everywhere"),
                                            fill(
                                                "plenty_sync_unpair_everywhere_info",
                                                &[&others.len().to_string()]
                                            )
                                        ),
                                    ),
                                    (
                                        "here".into(),
                                        fill("plenty_sync_unpair_here", &[&w("app_name")]),
                                    ),
                                ],
                                "here",
                            );
                        }
                    });
                }),
            );
            true
        }
        "use_offer" => {
            let Some((o, app)) = here(|h| h.offers.get(row).cloned()) else {
                return true;
            };
            let mut s = st.borrow_mut();
            here(|h| h.unpairing = Some(o.pairing.id.clone()));
            confirm(
                win,
                &mut s,
                "use_offer",
                &fill("plenty_sync_offer_title", &[&o.pairing.name]),
                &fill(
                    "plenty_sync_offer_body",
                    &[&app, &w("app_name"), &o.pairing.name],
                ),
                &w("plenty_sync_offer_use"),
                &w("cancel"),
                false,
            );
            true
        }
        _ => false,
    }
}

/// A confirm dialog's main button. True when it was one of these.
pub(crate) fn confirmed(
    win: &ClockWindow,
    st: &Rc<RefCell<St>>,
    phone: &dyn AppPhone,
    then: &str,
) -> bool {
    let Some(keep) = phone.sync_keep() else {
        return false;
    };
    match then {
        "pair_yes" => {
            if let Some(tx) = here(|h| h.pair_answer.take()) {
                let _ = tx.send(true);
            }
            say(win, Some(w("plenty_sync_waiting")));
        }
        "unpair_here" => {
            if let Some(id) = here(|h| h.unpairing.take()) {
                keep.remove_pair(&id, true, now_ms());
                // the other phone is told at the next contact
                soon(phone, &keep);
            }
            show_settings(win, &st.borrow(), phone);
        }
        "use_offer" => {
            let id = here(|h| h.unpairing.take());
            let offer = here(|h| {
                let o = h
                    .offers
                    .iter()
                    .find(|(o, _)| Some(&o.pairing.id) == id.as_ref())
                    .cloned();
                h.offers.retain(|(o, _)| Some(&o.pairing.id) != id.as_ref());
                o
            });
            if let Some((o, _)) = offer {
                if let Err(e) = runner::use_pairing(&keep, &o.pairing, now_ms()) {
                    say(win, Some(e));
                } else {
                    sync_now(win, st, phone);
                }
            }
            show_settings(win, &st.borrow(), phone);
        }
        "folder_stop" => {
            phone.stop_folder();
            show_settings(win, &st.borrow(), phone);
        }
        "lock_none" => {
            keep.set_lock(Lock::None);
            show_settings(win, &st.borrow(), phone);
        }
        _ => return false,
    }
    true
}

/// A confirm dialog's other button. True when it was one of these.
pub(crate) fn cancelled(was: Option<&str>) -> bool {
    match was {
        Some("pair_yes") => {
            if let Some(tx) = here(|h| h.pair_answer.take()) {
                let _ = tx.send(false);
            }
            true
        }
        Some("unpair_here" | "use_offer") => {
            here(|h| h.unpairing = None);
            true
        }
        _ => false,
    }
}

/// A choice made for these pages. True when it was one of these.
pub(crate) fn chose(
    win: &ClockWindow,
    st: &mut St,
    phone: &dyn AppPhone,
    what: &str,
    v: &str,
) -> bool {
    let Some(keep) = phone.sync_keep() else {
        return false;
    };
    match what {
        "folder_lock" => match v {
            "backup" => {
                if phone.has_backup_password() {
                    keep.set_lock(Lock::Backup);
                    show_settings(win, st, phone);
                } else {
                    confirm(
                        win,
                        st,
                        "nothing",
                        &w("plenty_sync_lock"),
                        &w("plenty_sync_no_backup_password"),
                        "OK",
                        &w("cancel"),
                        false,
                    );
                }
            }
            "own" => crate::phase3::soon(win, |win, st, _phone| {
                crate::phase3::ask_password(win, st, "folder_pw");
            }),
            "none" => confirm(
                win,
                st,
                "lock_none",
                &w("plenty_sync_lock_none_title"),
                &w("plenty_sync_lock_none_body"),
                &w("plenty_sync_lock_none_yes"),
                &w("cancel"),
                true,
            ),
            _ => {}
        },
        "unpair_how" => {
            let id = here(|h| h.unpairing.take());
            if let Some(id) = id {
                keep.remove_pair(&id, true, now_ms());
                if v == "everywhere" {
                    phone.unpair_everywhere(id);
                }
                soon(phone, &keep);
            }
            show_settings(win, st, phone);
        }
        _ => return false,
    }
    true
}

/// The folder's own password, typed twice.
pub(crate) fn folder_password(win: &ClockWindow, st: &St, phone: &dyn AppPhone, pass: &str) {
    if let Some(keep) = phone.sync_keep() {
        keep.set_lock(Lock::Own);
        if let Err(e) = keep.set_folder_password(Some(pass)) {
            say(win, Some(e));
        }
    }
    show_settings(win, st, phone);
}

fn sync_now(win: &ClockWindow, st: &Rc<RefCell<St>>, phone: &dyn AppPhone) {
    if here(|h| h.running) {
        return;
    }
    here(|h| h.running = true);
    say(win, Some(w("plenty_sync_syncing")));
    show_settings(win, &st.borrow(), phone);
    let wk = win.as_weak();
    phone.other_sync(
        runner::NOW_MS,
        true,
        Box::new(move |ran| {
            later(wk, move |win, st, phone| {
                here(|h| h.running = false);
                say(
                    win,
                    Some(ran.problem.unwrap_or_else(|| w("plenty_sync_done"))),
                );
                if let (Some(keep), Some(store)) = (phone.sync_keep(), st.borrow().clock.store()) {
                    schedule(phone, &keep, sync::minutes(&store));
                }
                if ran.changed > 0 {
                    let mut s = st.borrow_mut();
                    s.clock.reload(phone);
                }
                show_settings(win, &st.borrow(), phone);
            });
        }),
    );
}

// ---------------------------------------------------------------- pairing

fn checker(win: &ClockWindow) -> Box<dyn Fn(String, String) -> bool + Send + Sync> {
    let wk = win.as_weak();
    Box::new(move |name, code| {
        let (tx, rx) = std::sync::mpsc::channel::<bool>();
        later(wk.clone(), move |win, st, _phone| {
            here(|h| h.pair_answer = Some(tx));
            // the code has been used: it goes, and both people check the six digits
            win.set_dialog(0);
            let (title, body, yes, no) = settings::pair_check(&name, &code);
            confirm(win, &mut st.borrow_mut(), "pair_yes", &title, &body, &yes, &no, false);
        });
        rx.recv_timeout(std::time::Duration::from_secs(180))
            .unwrap_or(false)
    })
}

fn paired(win: &ClockWindow, st: &Rc<RefCell<St>>, phone: &dyn AppPhone, r: Result<String, PairProblem>) {
    here(|h| {
        h.pair_stop = None;
        h.pair_answer = None;
    });
    match r {
        Ok(name) => {
            let name = if name.is_empty() {
                w("plenty_sync_phone")
            } else {
                name
            };
            // back to the phone page
            {
                let mut s = st.borrow_mut();
                if s.nav.stack.last().map(String::as_str) == Some("pair") {
                    s.nav.stack.pop();
                }
            }
            show_settings(win, &st.borrow(), phone);
            // both phones are here and on the same Wi-Fi now: the first sync straight away
            sync_now(win, st, phone);
            say(win, Some(fill("plenty_sync_paired_with", &[&name])));
        }
        Err(PairProblem::Stopped) => {}
        Err(p) => {
            if win.get_dialog() == 33 {
                win.set_dialog(0);
            }
            say(win, Some(problem_words(&p)));
        }
    }
}

fn pair_show(win: &ClockWindow, phone: &dyn AppPhone) {
    let stop = Arc::new(AtomicBool::new(false));
    if let Some(old) = here(|h| h.pair_stop.replace(stop.clone())) {
        old.store(true, Ordering::Relaxed);
    }
    let wk = win.as_weak();
    let wk2 = win.as_weak();
    phone.pair(
        None,
        Box::new(move |link| {
            later(wk.clone(), move |win, st, _phone| {
                st.borrow_mut().p3.share_words = None;
                crate::phase3::show_code(
                    win,
                    &w("plenty_sync_show_code"),
                    &link,
                    &w("plenty_sync_qr"),
                    &fill("plenty_core_sync_qr_hint", &[&w("app_name")]),
                );
                // only one way to close it: the code stops working when it closes
                let g = win.global::<crate::P3G>();
                g.set_so_another(word("plenty_done").into());
                g.set_so_done(w("cancel").into());
            });
        }),
        checker(win),
        stop,
        Box::new(move |r| later(wk2, move |win, st, phone| paired(win, st, phone, r))),
    );
}

fn pair_scan(win: &ClockWindow, phone: &dyn AppPhone, code: String) {
    say(win, Some(w("plenty_sync_connecting")));
    let wk = win.as_weak();
    phone.pair(
        Some(code),
        Box::new(|_| {}),
        checker(win),
        Arc::new(AtomicBool::new(false)),
        Box::new(move |r| later(wk, move |win, st, phone| paired(win, st, phone, r))),
    );
}

/// The code was closed before anyone paired: nobody can use it any more.
pub(crate) fn code_closed() {
    if let Some(stop) = here(|h| h.pair_stop.take()) {
        stop.store(true, Ordering::Relaxed);
    }
}
