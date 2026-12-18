//! Phase 2's screens: the World, Timer and Stopwatch tabs, the app's own ringing screen and "Are you awake?", the
//! nightstand and the list of cities, wired to Clock's logic (`clock_logic::{world, timers, ringing, extras,
//! readout}`).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};

use clock::format::stopwatch as fmt_sw;
use clock_logic::events::{answer, Answer};
use clock_logic::{count, extras, fill, ringing, timers, w, world};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use crate::{
    ask_text, confirm, menu, say, strings, AppPhone, CityItem, ClockWindow, LapItem, SavedItem, St,
    TimerItem,
};

/// Shakes the shell has counted in the ring ringing now (set by the alarm hook).
pub(crate) static SHAKES: AtomicU32 = AtomicU32::new(0);

/// Phase 2's own state on screen.
#[derive(Default)]
pub(crate) struct P2 {
    /// The Timer tab's typed digits, name and Repeat.
    typed: String,
    name: String,
    repeat: bool,
    /// A saved timer being changed (Change), or the pad saving a new one (+ Add): its id, or "" for new.
    editing: Option<String>,
    /// Compare times: the slider's place (96 now).
    compare: f32,
    /// The cities shown in the list, by zone.
    places: Vec<clock::world::Place>,
    /// What was held: a city's, a saved timer's or a saved time's id.
    held: String,
    /// The ring on the ringing screen, and the screen to go back to.
    ring: Option<String>,
    ring_back: i32,
    proving: bool,
    word: String,
    shakes_from: u32,
    /// "Are you awake?" showing: the alarm.
    awake: Option<String>,
    /// The nightstand: the screen it came from, the hint said once, the screen saver.
    night_back: i32,
    night_hint: bool,
    /// The places found for "Weather for".
    pub(crate) weather_places: Vec<(String, String, String)>,
    /// The interval timer part being set (0 work, 1 rest, 2 rounds).
    part: usize,
}

fn h24(st: &St, phone: &dyn AppPhone) -> bool {
    st.look(phone).h24
}

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}

/// Puts `new` in place of what a list shows, changing only the rows that changed (so a screen reader isn't told
/// the whole list is new every second): None when the old list can be kept as it is.
fn changed<T: Clone + PartialEq + 'static>(old: ModelRc<T>, new: Vec<T>) -> Option<ModelRc<T>> {
    if let Some(vm) = old.as_any().downcast_ref::<VecModel<T>>() {
        if vm.row_count() == new.len() {
            for (i, row) in new.into_iter().enumerate() {
                if vm.row_data(i).as_ref() != Some(&row) {
                    vm.set_row_data(i, row);
                }
            }
            return None;
        }
    }
    Some(model(new))
}

fn hand(deg: f32, len: f32) -> String {
    let r = deg.to_radians();
    format!(
        "M 100 100 L {:.1} {:.1}",
        100.0 + len * r.sin(),
        100.0 - len * r.cos()
    )
}

// ---------------------------------------------------------------- World

pub(crate) fn show_world(win: &ClockWindow, st: &mut St, phone: &dyn AppPhone) {
    let g = win.global::<crate::WorldG>();
    let h = h24(st, phone);
    let home = world::home(phone, h);
    g.set_show_home(st.clock.settings.bool("home_city"));
    g.set_home_time(home.time.clone().into());
    g.set_home_half(home.half.clone().into());
    g.set_home_date(home.date.clone().into());
    g.set_home_city(home.city.clone().into());
    g.set_home_spoken(format!("{}, {} {}, {}", home.city, home.time, home.half, home.date).into());
    g.set_hour_hand(hand(home.hour_deg, 45.0).into());
    g.set_minute_hand(hand(home.minute_deg, 68.0).into());
    let pos = if st.p2.compare == 0.0 {
        96.0
    } else {
        st.p2.compare
    };
    let (off, words) = world::compare(phone, pos.round() as i32, h);
    g.set_compare(pos);
    g.set_compare_words(words.into());
    g.set_w_compare(w("clk_compare_times").into());
    g.set_w_your_cities(w("clk_your_cities").into());
    g.set_w_hold_hint(w("clk_hold_city").into());
    g.set_w_empty(w("clk_no_cities").into());
    let cards: Vec<CityItem> = world::cards(phone, &st.clock, off, h)
        .into_iter()
        .map(|c| CityItem {
            id: c.id.into(),
            name: c.name.into(),
            line: c.line.into(),
            time: c.time.into(),
            half: c.half.into(),
        })
        .collect();
    if let Some(m) = changed(g.get_cities(), cards) {
        g.set_cities(m);
    }
}

fn show_places(win: &ClockWindow, st: &mut St, query: &str) {
    let g = win.global::<crate::PlacesG>();
    let found: Vec<clock::world::Place> =
        clock::world::search(query).into_iter().take(80).collect();
    g.set_title(w("clk_add_city").into());
    g.set_hint(w("clk_search_cities").into());
    g.set_places(model(
        found
            .iter()
            .map(|p| CityItem {
                id: p.zone.clone().into(),
                name: p.name.clone().into(),
                line: p.zone.replace('_', " ").into(),
                time: SharedString::new(),
                half: SharedString::new(),
            })
            .collect(),
    ));
    st.p2.places = found;
}

// ---------------------------------------------------------------- Timer

pub(crate) fn show_timer(win: &ClockWindow, st: &mut St, phone: &dyn AppPhone) {
    let g = win.global::<crate::TimerG>();
    let now = phone.now();
    let list = timers::load(phone);
    g.set_w_running(fill("clk_running_n", &[&list.len().to_string()]).into());
    let items: Vec<TimerItem> = list
        .iter()
        .map(|t| {
            let name = if t.label.trim().is_empty() {
                w("clk_timer")
            } else {
                t.label.clone()
            };
            let left = clock::format::hms(t.left_now(now));
            TimerItem {
                id: t.id.clone().into(),
                spoken: fill("clk_time_left_spoken", &[&name, &left]).into(),
                name: name.into(),
                of: timers::of_words(t).into(),
                left: left.into(),
                progress: timers::progress(t, now),
                running: t.running && t.left_now(now) > 0,
            }
        })
        .collect();
    if let Some(m) = changed(g.get_timers(), items) {
        g.set_timers(m);
    }
    let p = &st.p2;
    g.set_display(clock::timers::typed_display(&p.typed).into());
    let secs = clock::timers::typed_seconds(&p.typed);
    g.set_display_spoken(
        if secs == 0 {
            w("clk_set_timer")
        } else {
            clock::format::hms_short(secs * 1000)
        }
        .into(),
    );
    g.set_name_words(p.name.clone().into());
    g.set_repeat(p.repeat);
    g.set_w_set(
        w(if p.editing.is_some() {
            "clk_change_saved_timer"
        } else {
            "clk_set_timer"
        })
        .into(),
    );
    g.set_w_add_minute(w("clk_add_minute").into());
    g.set_w_pause(w("clk_pause").into());
    g.set_w_resume(w("clk_resume").into());
    g.set_w_reset(w("clk_reset").into());
    g.set_w_delete(plenty_ui::words::word("delete").into());
    g.set_w_add_name(w("clk_add_name").into());
    g.set_w_repeat(w("clk_repeat_timer").into());
    g.set_w_save(w("clk_save").into());
    g.set_w_start(w("clk_start").into());
    g.set_w_saved(w("clk_saved_timers").into());
    g.set_w_add(w("clk_add").into());
    g.set_w_saved_hint(w("clk_saved_timers_hint").into());
    g.set_presets(strings(
        st.clock
            .presets()
            .iter()
            .map(|(_, p)| timers::preset_words(p))
            .collect(),
    ));
    let s = &st.clock.settings;
    let (wk, rs, rd) = clock::timers::interval_settings(
        s.int("interval_work"),
        s.int("interval_rest"),
        s.int("interval_rounds"),
    );
    g.set_w_interval(w("clk_intervals").into());
    g.set_interval_line(w("clk_intervals_info").into());
    g.set_w_work(w("clk_interval_work").into());
    g.set_w_rest(w("clk_interval_rest").into());
    g.set_w_rounds(w("clk_interval_rounds").into());
    g.set_interval_work(fill("clk_interval_seconds", &[&wk.to_string()]).into());
    g.set_interval_rest(fill("clk_interval_seconds", &[&rs.to_string()]).into());
    g.set_interval_rounds(rd.to_string().into());
    g.set_w_interval_start(w("clk_interval_start").into());
    g.set_w_interval_stop(w("clk_interval_stop").into());
    match timers::interval(phone) {
        Some(iv) => {
            let ph = iv.phase(now);
            g.set_interval_on(true);
            g.set_interval_now(ph.words(iv.rounds).into());
            g.set_interval_left(clock::format::hms(ph.left_ms).into());
        }
        None => g.set_interval_on(false),
    }
}

// ---------------------------------------------------------------- Stopwatch

pub(crate) fn show_watch(win: &ClockWindow, st: &mut St, phone: &dyn AppPhone) {
    let g = win.global::<crate::WatchG>();
    let sw = timers::stopwatch(phone);
    let now = phone.now();
    let e = sw.elapsed(now);
    let text = fmt_sw(e);
    let (main, small) = match text.rfind('.') {
        Some(i) => (
            text.get(..i).unwrap_or("").to_string(),
            text.get(i..).unwrap_or("").to_string(),
        ),
        None => (text.clone(), String::new()),
    };
    g.set_time(main.into());
    g.set_hundredths(small.into());
    g.set_time_spoken(clock::format::hms(e).into());
    g.set_running(sw.running());
    g.set_has_time(e > 0);
    g.set_w_lap(w("clk_lap").into());
    g.set_w_start(w("clk_start").into());
    g.set_w_pause(w("clk_pause").into());
    g.set_w_reset(w("clk_reset").into());
    g.set_w_laps(count("clk_laps", sw.laps.len() as i64).into());
    g.set_w_fastest(w("clk_fastest").into());
    g.set_w_slowest(w("clk_slowest").into());
    g.set_w_save(w("clk_save_laps").into());
    g.set_w_save_line(w("clk_save_laps_line").into());
    g.set_w_saved(w("clk_saved_times").into());
    let marks = clock::stopwatch::marks(&sw.laps);
    let laps: Vec<LapItem> = (0..sw.laps.len())
        .rev()
        .filter_map(|i| {
            let (name, split, total) = clock::stopwatch::lap_row(&sw.laps, i)?;
            let mark = match marks.get(i) {
                Some(clock::stopwatch::Mark::Fastest) => 1,
                Some(clock::stopwatch::Mark::Slowest) => 2,
                _ => 0,
            };
            let mut spoken = fill("clk_lap_spoken", &[&name, &split, &total]);
            if mark > 0 {
                spoken = format!(
                    "{spoken}, {}",
                    w(if mark == 1 {
                        "clk_fastest"
                    } else {
                        "clk_slowest"
                    })
                );
            }
            Some(LapItem {
                name: name.into(),
                split: split.into(),
                total: total.into(),
                mark,
                spoken: spoken.into(),
            })
        })
        .collect();
    if let Some(m) = changed(g.get_laps(), laps) {
        g.set_laps(m);
    }
    let tz = clock_logic::plan::tz(phone);
    let h = h24(st, phone);
    let saved: Vec<SavedItem> = st
        .clock
        .saved_times()
        .iter()
        .map(|(id, t)| SavedItem {
            id: (*id).into(),
            name: t.name.clone().into(),
            line: clock::stopwatch::saved_line(t, &tz, h).into(),
            total: fmt_sw(t.total).into(),
        })
        .collect();
    if let Some(m) = changed(g.get_saved(), saved) {
        g.set_saved(m);
    }
}

// ---------------------------------------------------------------- ringing

/// Shows the ringing screen for what's ringing now (once unlocked since the start: before that the shell's plain
/// screen rings). False when nothing rings.
pub(crate) fn ring_check(win: &ClockWindow, st: &mut St, phone: &dyn AppPhone) -> bool {
    let now_ringing = phone.ringing().filter(|_| phone.unlocked());
    match (now_ringing, st.p2.ring.clone()) {
        (Some(id), Some(was)) if id == was => true,
        (Some(id), _) => {
            if win.get_screen() != 10 {
                st.p2.ring_back = win.get_screen();
            }
            // Android started the screen again mid-ring: the challenge comes back as it was
            let kept = RING_KEPT
                .lock()
                .ok()
                .and_then(|k| k.clone())
                .filter(|(kid, _, _)| *kid == id);
            st.p2.ring = Some(id);
            st.p2.proving = kept.is_some();
            st.p2.word.clear();
            if let Some((_, word, from)) = kept {
                st.p2.word = word;
                st.p2.shakes_from = from;
            }
            win.global::<crate::RingG>().set_typed(SharedString::new());
            win.global::<crate::RingG>().set_wrong(SharedString::new());
            phone.over_lock(true);
            show_ring(win, st, phone);
            win.set_screen(10);
            // waking up to Plenty Music: Clock's own ringing screen asks Music to play now
            phone.hand_over();
            win.set_live(500);
            true
        }
        (None, Some(_)) => {
            leave_ring(win, st, phone);
            false
        }
        (None, None) => false,
    }
}

/// The challenge in progress, by ring: kept for the process's life, so a screen Android starts again mid-ring
/// carries on with it (the ring id, the word, the shakes counted before).
static RING_KEPT: std::sync::Mutex<Option<(String, String, u32)>> = std::sync::Mutex::new(None);

fn keep_ring(id: &str, word: &str, shakes_from: u32) {
    if let Ok(mut k) = RING_KEPT.lock() {
        *k = Some((id.to_string(), word.to_string(), shakes_from));
    }
}

fn leave_ring(win: &ClockWindow, st: &mut St, phone: &dyn AppPhone) {
    if let Ok(mut k) = RING_KEPT.lock() {
        *k = None;
    }
    st.p2.ring = None;
    st.p2.proving = false;
    phone.over_lock(false);
    if win.get_screen() == 10 {
        let back = if st.p2.ring_back == 10 || st.p2.ring_back == 11 {
            0
        } else {
            st.p2.ring_back
        };
        win.set_screen(back);
        refresh(win, st, phone);
    }
}

pub(crate) fn show_ring(win: &ClockWindow, st: &mut St, phone: &dyn AppPhone) {
    let Some(id) = st.p2.ring.clone() else { return };
    let v = ringing::view(phone, &st.clock, &id);
    let g = win.global::<crate::RingG>();
    g.set_kind(v.kind.into());
    g.set_time(v.time.into());
    g.set_half(v.half.into());
    g.set_label(v.label.into());
    g.set_date(v.date.into());
    g.set_more(v.more.into());
    g.set_no_more(v.no_more.into());
    g.set_stop(v.stop.into());
    g.set_slide(v.slide);
    g.set_challenge(v.challenge.clone().into());
    g.set_big(v.big);
    g.set_proving(st.p2.proving);
    g.set_w_stop(w("clk_stop").into());
    g.set_w_type_title(w("clk_challenge_type_title").into());
    g.set_w_type_hint(w("clk_challenge_hint").into());
    g.set_word(st.p2.word.clone().into());
    g.set_word_spoken(clock::challenge::spoken(&st.p2.word).into());
    g.set_w_shake_title(w("clk_challenge_shake_title").into());
    let done = i64::from(
        SHAKES
            .load(Ordering::Relaxed)
            .saturating_sub(st.p2.shakes_from),
    );
    g.set_shakes_words(clock::challenge::shakes_words(done, v.shakes).into());
    g.set_shakes_done(done as f32 / v.shakes.max(1) as f32);
    if st.p2.proving && v.challenge == "shake" && done >= v.shakes {
        stop_ring(win, st, phone, Answer::Stop);
    }
}

fn stop_ring(win: &ClockWindow, st: &mut St, phone: &dyn AppPhone, how: Answer) {
    let Some(id) = st.p2.ring.clone() else { return };
    phone.stop_ringing();
    answer(phone, &mut st.clock, &id, how);
    leave_ring(win, st, phone);
}

fn random() -> u64 {
    let id = clock_logic::keep::new_id(None).replace('-', "");
    u64::from_str_radix(id.get(..16).unwrap_or("0"), 16).unwrap_or(0)
}

// ---------------------------------------------------------------- Are you awake?

pub(crate) fn awake_check(win: &ClockWindow, st: &mut St, phone: &dyn AppPhone) {
    match extras::awaiting(phone, &st.clock) {
        Some((id, left)) => {
            let g = win.global::<crate::AwakeG>();
            let name = st
                .clock
                .alarm(&id)
                .map(|a| a.label.trim().to_string())
                .filter(|l| !l.is_empty())
                .unwrap_or_else(|| w("clk_alarm"));
            g.set_title(w("clk_awake_title").into());
            g.set_line(fill("clk_awake_text", &[&name]).into());
            g.set_left(fill("clk_awake_left", &[&((left + 999) / 1000).to_string()]).into());
            g.set_button(w("clk_im_awake").into());
            if st.p2.awake.is_none() {
                st.p2.awake = Some(id);
                phone.over_lock(true);
                win.set_screen(11);
                win.set_live(500);
            }
        }
        None => {
            if st.p2.awake.take().is_some() {
                phone.over_lock(false);
                if win.get_screen() == 11 {
                    win.set_screen(0);
                }
            }
        }
    }
}

// ---------------------------------------------------------------- the nightstand

pub(crate) fn open_night(win: &ClockWindow, st: &mut St, phone: &dyn AppPhone) {
    if win.get_screen() != 12 {
        st.p2.night_back = win.get_screen();
    }
    let s = &st.clock.settings;
    phone.keep_on(true);
    phone.bars(true);
    phone.brightness(Some(s.int("night_bright").clamp(1, 100) as f32 / 100.0));
    win.set_screen(12);
    show_night(win, st, phone);
    if !st.p2.night_hint {
        st.p2.night_hint = true;
        win.set_message(w("clk_night_leave").into());
    }
}

pub(crate) fn leave_night(win: &ClockWindow, st: &mut St, phone: &dyn AppPhone) {
    phone.brightness(None);
    phone.keep_on(false);
    phone.bars(false);
    win.set_screen(st.p2.night_back);
    refresh(win, st, phone);
}

pub(crate) fn show_night(win: &ClockWindow, st: &mut St, phone: &dyn AppPhone) {
    let g = win.global::<crate::NightG>();
    let h = h24(st, phone);
    let s = &st.clock.settings;
    let tz = clock_logic::plan::tz(phone);
    let now = phone.now();
    let z = jiff::Timestamp::from_millisecond(now)
        .unwrap_or(jiff::Timestamp::UNIX_EPOCH)
        .to_zoned(tz.clone());
    let (time, half) = world::split_time(&clock::format::time_text(z.hour(), z.minute(), h));
    g.set_time(time.clone().into());
    g.set_half(half.clone().into());
    g.set_seconds(if s.bool("night_seconds") {
        format!(":{:02}", z.second()).into()
    } else {
        SharedString::new()
    });
    let date = world::long_date(z.date());
    g.set_date(date.clone().into());
    let rings = clock_logic::plan::rings(phone, &st.clock);
    let next = clock_logic::plan::next_alarm(&rings)
        .map(|r| {
            fill(
                "clk_night_next",
                &[
                    &clock::schedule::day_and_time(r.at, &tz, h),
                    &clock::format::until_text(r.at, now),
                ],
            )
        })
        .unwrap_or_default();
    g.set_next(next.clone().into());
    g.set_red(s.bool("night_red"));
    // it never burns in: a little way each minute, round a small square
    let m = i64::from(z.minute()) + i64::from(z.hour()) * 60;
    let step = |n: i64| ((n % 9) - 4) as f32 * 6.0;
    g.set_shift_x(step(m));
    g.set_shift_y(step(m / 9 + m * 4));
    g.set_spoken(format!("{time} {half}, {date}. {next}").into());
}

// ---------------------------------------------------------------- everything at once

/// Draws the tab or screen showing now afresh.
pub(crate) fn refresh(win: &ClockWindow, st: &mut St, phone: &dyn AppPhone) {
    match win.get_screen() {
        0 => match win.get_tab() {
            0 => crate::show_tab(win, st, phone),
            1 => show_world(win, st, phone),
            2 => show_timer(win, st, phone),
            3 => show_watch(win, st, phone),
            _ => {}
        },
        10 => show_ring(win, st, phone),
        12 => show_night(win, st, phone),
        _ => {}
    }
    set_live(win, st, phone);
}

/// Whether the screen needs redrawing a few times a second.
fn set_live(win: &ClockWindow, st: &St, phone: &dyn AppPhone) {
    let now = phone.now();
    // the stopwatch's hundredths need a tenth of a second; everything else changes by the second or the minute
    let live = match win.get_screen() {
        0 => match win.get_tab() {
            1 => 1000,
            2 if timers::load(phone)
                .iter()
                .any(|t| t.running && t.left_now(now) > 0)
                || timers::interval(phone).is_some() =>
            {
                250
            }
            3 if timers::stopwatch(phone).running() => 60,
            _ => 0,
        },
        10..=12 => 500,
        _ => 0,
    };
    win.set_live(live);
    let live = live > 0;
    if win.get_screen() == 0 && (2..=3).contains(&win.get_tab()) {
        phone.keep_on(live && st.clock.settings.bool("keep_screen_on"));
    }
}

/// Opens the app at a place (a shortcut, a notification, the tile, a widget, the screen saver).
pub(crate) fn open_at(win: &ClockWindow, st: &mut St, phone: &dyn AppPhone, place: &str) {
    match place {
        "world" => win.set_tab(1),
        "timer" => win.set_tab(2),
        "stopwatch" => win.set_tab(3),
        "nightstand" => {
            open_night(win, st, phone);
            return;
        }
        "timer_0" | "timer_1" => {
            let n = usize::from(place == "timer_1");
            let preset = st.clock.presets().get(n).map(|(_, p)| (*p).clone());
            win.set_tab(2);
            if let Some(p) = preset {
                timers::start(
                    phone,
                    &mut st.clock,
                    p.seconds,
                    &p.label,
                    p.repeat,
                    &p.sound,
                );
            }
        }
        "new_alarm" => {
            win.set_tab(0);
            win.invoke_new_alarm();
            return;
        }
        _ => win.set_tab(0),
    }
    win.set_screen(0);
    refresh(win, st, phone);
}

/// Wires phase 2's screens.
pub(crate) fn wire(win: &ClockWindow, st: &Rc<RefCell<St>>, phone: &Rc<dyn AppPhone>) {
    macro_rules! g_on {
        ($g:ident, $set:ident, $win:ident, $s:ident, $phone:ident, || $body:block) => {
            g_on!($g, $set, $win, $s, $phone, | | $body)
        };
        ($g:ident, $set:ident, $win:ident, $s:ident, $phone:ident, |$($arg:pat_param),*| $body:block) => {{
            let w2 = win.as_weak();
            let st = st.clone();
            let phone = phone.clone();
            win.global::<crate::$g>().$set(move |$($arg),*| {
                let Some($win) = w2.upgrade() else { return };
                let Ok(mut guard) = st.try_borrow_mut() else { return };
                let $s: &mut St = &mut guard;
                let $phone: &dyn AppPhone = phone.as_ref();
                let _ = (&$win, &$s, &$phone);
                $body
            });
        }};
    }
    macro_rules! w_on {
        ($set:ident, $win:ident, $s:ident, $phone:ident, || $body:block) => {
            w_on!($set, $win, $s, $phone, | | $body)
        };
        ($set:ident, $win:ident, $s:ident, $phone:ident, |$($arg:pat_param),*| $body:block) => {{
            let w2 = win.as_weak();
            let st = st.clone();
            let phone = phone.clone();
            win.$set(move |$($arg),*| {
                let Some($win) = w2.upgrade() else { return };
                let Ok(mut guard) = st.try_borrow_mut() else { return };
                let $s: &mut St = &mut guard;
                let $phone: &dyn AppPhone = phone.as_ref();
                let _ = (&$win, &$s, &$phone);
                $body
            });
        }};
    }
    // the frame
    w_on!(on_live_tick, win, s, phone, || {
        if win.get_screen() == 10 && !ring_check(&win, s, phone) {
            return;
        }
        if win.get_screen() == 11 || s.p2.awake.is_some() {
            awake_check(&win, s, phone);
        }
        refresh(&win, s, phone);
    });
    w_on!(on_night_left, win, s, phone, || {
        leave_night(&win, s, phone);
    });
    // World
    w_on!(on_add_city, win, s, phone, || {
        show_places(&win, s, "");
        win.global::<crate::PlacesG>()
            .set_query(SharedString::new());
        win.set_screen(13);
    });
    g_on!(PlacesG, on_searched, win, s, phone, |q| {
        show_places(&win, s, &q);
    });
    g_on!(PlacesG, on_go_back, win, s, phone, || {
        win.set_screen(0);
    });
    g_on!(PlacesG, on_picked, win, s, phone, |zone| {
        let place =
            s.p2.places
                .iter()
                .find(|p| p.zone == zone.as_str())
                .cloned();
        win.set_screen(0);
        if let Some(p) = place {
            let added = world::add(phone, &mut s.clock, &p);
            say(
                &win,
                Some(if added {
                    fill("clk_city_added", &[&p.name])
                } else {
                    w("clk_city_there")
                }),
            );
        }
        show_world(&win, s, phone);
    });
    g_on!(WorldG, on_compare_moved, win, s, phone, |v| {
        s.p2.compare = v;
        show_world(&win, s, phone);
    });
    g_on!(WorldG, on_city_held, win, s, phone, |id| {
        s.p2.held = id.to_string();
        menu(
            &win,
            &[
                (w("clk_move_up"), false),
                (w("clk_move_down"), false),
                (w("clk_share_with_someone"), false),
                (w("clk_remove"), true),
            ],
            4,
        );
    });
    // Timer
    g_on!(TimerG, on_add_minute, win, s, phone, |id| {
        timers::add_minute(phone, &mut s.clock, &id);
        refresh(&win, s, phone);
    });
    g_on!(TimerG, on_pause_resume, win, s, phone, |id| {
        let now = phone.now();
        let running = timers::load(phone)
            .iter()
            .any(|t| t.id == id.as_str() && t.running && t.left_now(now) > 0);
        if running {
            timers::pause(phone, &mut s.clock, &id);
        } else {
            timers::resume(phone, &mut s.clock, &id);
        }
        refresh(&win, s, phone);
    });
    g_on!(TimerG, on_reset, win, s, phone, |id| {
        let t = timers::load(phone)
            .into_iter()
            .find(|t| t.id == id.as_str());
        // reset once: its full time, paused; again when it's already there: off the list
        match t {
            Some(t) if !t.running && t.left == t.total => timers::remove(phone, &mut s.clock, &id),
            _ => timers::reset(phone, &mut s.clock, &id),
        }
        refresh(&win, s, phone);
    });
    g_on!(TimerG, on_key, win, s, phone, |k| {
        s.p2.typed = plenty_ui::keypad::press(&s.p2.typed, &k, 6);
        show_timer(&win, s, phone);
    });
    g_on!(TimerG, on_key_held, win, s, phone, |k| {
        if k.as_str() == "del" {
            s.p2.typed.clear();
            show_timer(&win, s, phone);
        }
    });
    g_on!(TimerG, on_add_name, win, s, phone, || {
        let name = s.p2.name.clone();
        ask_text(
            &win,
            s,
            "timer_name",
            &w("clk_name_timer"),
            &w("clk_timer_name"),
            &w("clk_name_hint"),
            &name,
        );
    });
    g_on!(TimerG, on_toggle_repeat, win, s, phone, || {
        s.p2.repeat = !s.p2.repeat;
        if s.p2.repeat {
            say(&win, Some(w("clk_repeat_timer_info")));
        }
        show_timer(&win, s, phone);
    });
    g_on!(TimerG, on_save, win, s, phone, || {
        let secs = clock::timers::typed_seconds(&s.p2.typed);
        if secs <= 0 {
            say(&win, Some(w("clk_type_some_time")));
            return;
        }
        let editing = s.p2.editing.take();
        let id = editing.as_deref().filter(|i| !i.is_empty());
        let (name, repeat) = (s.p2.name.clone(), s.p2.repeat);
        timers::save_preset(phone, &mut s.clock, id, secs, &name, repeat);
        s.p2.typed.clear();
        s.p2.name.clear();
        s.p2.repeat = false;
        say(&win, Some(w("clk_preset_saved")));
        show_timer(&win, s, phone);
    });
    g_on!(TimerG, on_start, win, s, phone, || {
        let secs = clock::timers::typed_seconds(&s.p2.typed);
        if secs <= 0 {
            say(&win, Some(w("clk_type_some_time")));
            return;
        }
        let (name, repeat) = (s.p2.name.clone(), s.p2.repeat);
        timers::start(phone, &mut s.clock, secs, &name, repeat, "");
        s.p2.typed.clear();
        s.p2.name.clear();
        s.p2.repeat = false;
        s.p2.editing = None;
        refresh(&win, s, phone);
    });
    g_on!(TimerG, on_preset_tapped, win, s, phone, |i| {
        let p = usize::try_from(i)
            .ok()
            .and_then(|i| s.clock.presets().get(i).map(|(_, p)| (*p).clone()));
        if let Some(p) = p {
            timers::start(phone, &mut s.clock, p.seconds, &p.label, p.repeat, &p.sound);
            refresh(&win, s, phone);
        }
    });
    g_on!(TimerG, on_preset_held, win, s, phone, |i| {
        let id = usize::try_from(i)
            .ok()
            .and_then(|i| s.clock.presets().get(i).map(|(id, _)| id.to_string()));
        if let Some(id) = id {
            s.p2.held = id;
            menu(
                &win,
                &[
                    (w("clk_change"), false),
                    (w("clk_move_earlier"), false),
                    (w("clk_move_later"), false),
                    (w("clk_remove"), true),
                ],
                5,
            );
        }
    });
    g_on!(TimerG, on_add_preset, win, s, phone, || {
        // the pad saves a new one: type the time (and a name), then Save
        s.p2.editing = Some(String::new());
        say(&win, Some(w("clk_add_saved_timer")));
        show_timer(&win, s, phone);
    });
    g_on!(TimerG, on_interval_go, win, s, phone, || {
        if timers::interval(phone).is_some() {
            timers::interval_stop(phone, true);
        } else {
            timers::interval_start(phone, &s.clock);
        }
        refresh(&win, s, phone);
    });
    g_on!(TimerG, on_interval_part, win, s, phone, |i| {
        let part = usize::try_from(i).unwrap_or(0).min(2);
        s.p2.part = part;
        let (key, title, list): (&str, String, Vec<i64>) = match part {
            0 => (
                "interval_work",
                w("clk_interval_work"),
                vec![10, 15, 20, 30, 40, 45, 60, 90, 120, 180, 300],
            ),
            1 => (
                "interval_rest",
                w("clk_interval_rest"),
                vec![0, 5, 10, 15, 20, 30, 45, 60, 90, 120],
            ),
            _ => (
                "interval_rounds",
                w("clk_interval_rounds"),
                vec![1, 2, 3, 4, 5, 6, 8, 10, 12, 15, 20],
            ),
        };
        let now = s.clock.settings.int(key).to_string();
        let options = list
            .iter()
            .map(|n| {
                (
                    n.to_string(),
                    if part == 2 {
                        n.to_string()
                    } else {
                        fill("clk_interval_seconds", &[&n.to_string()])
                    },
                )
            })
            .collect();
        crate::choose(&win, s, key, &title, options, &now);
    });
    // Stopwatch
    g_on!(WatchG, on_lap, win, s, phone, || {
        let mut sw = timers::stopwatch(phone);
        sw.lap(phone.now());
        timers::save_stopwatch(phone, &sw);
        show_watch(&win, s, phone);
    });
    g_on!(WatchG, on_start_pause, win, s, phone, || {
        let mut sw = timers::stopwatch(phone);
        if sw.running() {
            sw.pause(phone.now());
        } else {
            sw.start(phone.now());
        }
        timers::save_stopwatch(phone, &sw);
        refresh(&win, s, phone);
    });
    g_on!(WatchG, on_reset, win, s, phone, || {
        let mut sw = timers::stopwatch(phone);
        sw.reset();
        timers::save_stopwatch(phone, &sw);
        win.global::<crate::WatchG>().set_laps(model(vec![]));
        refresh(&win, s, phone);
    });
    g_on!(WatchG, on_save, win, s, phone, || {
        let tz = clock_logic::plan::tz(phone);
        let name = clock::stopwatch::default_name(phone.now(), &tz);
        ask_text(
            &win,
            s,
            "save_laps",
            &w("clk_save_laps"),
            &w("clk_saved_time_name"),
            &w("clk_save_laps_hint"),
            &name,
        );
    });
    g_on!(WatchG, on_saved_tapped, win, s, phone, |id| {
        s.p2.held = id.to_string();
        menu(
            &win,
            &[
                (w("clk_share"), false),
                (w("clk_save_as_file"), false),
                (w("clk_rename"), false),
                (w("clk_delete"), true),
            ],
            6,
        );
    });
    // the ringing screen
    g_on!(RingG, on_snoozed, win, s, phone, || {
        stop_ring(&win, s, phone, Answer::Snooze);
    });
    g_on!(RingG, on_stopped, win, s, phone, || {
        let Some(id) = s.p2.ring.clone() else { return };
        let v = ringing::view(phone, &s.clock, &id);
        if v.challenge != "off" && !s.p2.proving {
            s.p2.proving = true;
            let before = s.p2.word.clone();
            s.p2.word = ringing::word(random(), Some(&before));
            s.p2.shakes_from = SHAKES.load(Ordering::Relaxed);
            keep_ring(&id, &s.p2.word, s.p2.shakes_from);
            show_ring(&win, s, phone);
            return;
        }
        stop_ring(&win, s, phone, Answer::Stop);
    });
    g_on!(RingG, on_check_word, win, s, phone, |typed| {
        let g = win.global::<crate::RingG>();
        if ringing::typed_right(&s.p2.word, &typed) {
            g.set_typed(SharedString::new());
            g.set_wrong(SharedString::new());
            stop_ring(&win, s, phone, Answer::Stop);
        } else {
            g.set_typed(SharedString::new());
            g.set_wrong(clock::challenge::wrong_words().into());
        }
    });
    // Are you awake?
    g_on!(AwakeG, on_yes, win, s, phone, || {
        if let Some(id) = s.p2.awake.take() {
            extras::awake_yes(phone, &mut s.clock, &id);
        }
        phone.over_lock(false);
        win.set_screen(0);
        say(&win, Some(w("clk_awake_done")));
        refresh(&win, s, phone);
    });
}

/// A menu item picked on one of phase 2's menus (4 a city, 5 a saved timer, 6 a saved time).
pub(crate) fn menu_picked(
    win: &ClockWindow,
    st: &mut St,
    phone: &dyn AppPhone,
    which: i32,
    i: i32,
) {
    let id = st.p2.held.clone();
    match (which, i) {
        (4, 0 | 1) => world::move_city(phone, &mut st.clock, &id, if i == 0 { -1 } else { 1 }),
        (4, 2) => crate::phase3::soon(win, move |win, st, phone| {
            crate::phase3::share(win, st, phone, std::slice::from_ref(&id))
        }),
        (4, 3) => {
            let name = st
                .clock
                .cities()
                .iter()
                .find(|(c, _)| *c == id)
                .map(|(_, c)| c.name.clone())
                .unwrap_or_default();
            let bin = st.saved.shared.use_bin;
            st.clock.delete(phone, &id, bin);
            st.undo = if bin { vec![id] } else { vec![] };
            win.set_message(fill("clk_removed_city", &[&name]).into());
            win.set_can_undo(bin);
        }
        (5, 0) => {
            let p = st
                .clock
                .presets()
                .iter()
                .find(|(x, _)| *x == id)
                .map(|(_, p)| (*p).clone());
            if let Some(p) = p {
                let secs = p.seconds.clamp(0, 99 * 3600 + 99 * 60 + 99);
                st.p2.typed = format!("{:02}{:02}{:02}", secs / 3600, (secs / 60) % 60, secs % 60)
                    .trim_start_matches('0')
                    .to_string();
                st.p2.name = p.label.clone();
                st.p2.repeat = p.repeat;
                st.p2.editing = Some(id);
            }
        }
        (5, 1 | 2) => timers::move_preset(phone, &mut st.clock, &id, if i == 1 { -1 } else { 1 }),
        (5, 3) => {
            let bin = st.saved.shared.use_bin;
            st.clock.delete(phone, &id, bin);
            st.undo = if bin { vec![id] } else { vec![] };
            win.set_message(w("clk_moved_to_bin").into());
            win.set_can_undo(bin);
        }
        (6, _) => {
            let tz = clock_logic::plan::tz(phone);
            let h = h24(st, phone);
            let Some(t) = st
                .clock
                .saved_times()
                .iter()
                .find(|(x, _)| *x == id)
                .map(|(_, t)| (*t).clone())
            else {
                return;
            };
            match i {
                0 => phone.share_text(&t.name, &clock::stopwatch::saved_words(&t, &tz, h)),
                1 => phone.save_file(
                    &clock::stopwatch::csv_file_name(&t),
                    "text/csv",
                    clock::stopwatch::saved_csv(&t).into_bytes(),
                ),
                2 => ask_text(
                    win,
                    st,
                    "rename_saved",
                    &w("clk_rename"),
                    &w("clk_saved_time_name"),
                    &w("clk_save_laps_hint"),
                    &t.name,
                ),
                _ => confirm(
                    win,
                    st,
                    "delete_saved",
                    &w("clk_delete_saved"),
                    &t.name,
                    &w("clk_delete"),
                    &w("cancel"),
                    true,
                ),
            }
        }
        _ => {}
    }
    refresh(win, st, phone);
}

/// A line of text typed for phase 2 (a timer's name, a saved time's). True when it was one of these.
pub(crate) fn text_done(
    win: &ClockWindow,
    st: &mut St,
    phone: &dyn AppPhone,
    what: &str,
    text: &str,
) -> bool {
    match what {
        "timer_name" => {
            st.p2.name = text.trim().chars().take(clock::record::MAX_LABEL).collect();
        }
        "save_laps" => {
            let tz = clock_logic::plan::tz(phone);
            let sw = timers::stopwatch(phone);
            let now = phone.now();
            let t = sw.save(text, &clock::stopwatch::default_name(now, &tz), now, now);
            let id = clock_logic::keep::new_id(st.clock.prefix.as_deref());
            st.clock.put_item(phone, &id, clock::record::Item::Laps(t));
            say(win, Some(w("clk_saved")));
        }
        "rename_saved" => {
            let id = st.p2.held.clone();
            let t = st
                .clock
                .saved_times()
                .iter()
                .find(|(x, _)| *x == id)
                .map(|(_, t)| (*t).clone());
            if let Some(mut t) = t {
                let n: String = text.trim().chars().take(60).collect();
                if !n.is_empty() {
                    t.name = n;
                    st.clock.put_item(phone, &id, clock::record::Item::Laps(t));
                }
            }
        }
        _ => return false,
    }
    refresh(win, st, phone);
    true
}

/// A confirmed dialog for phase 2. True when it was one of these.
pub(crate) fn confirmed(win: &ClockWindow, st: &mut St, phone: &dyn AppPhone, what: &str) -> bool {
    if what != "delete_saved" {
        return false;
    }
    let id = st.p2.held.clone();
    let bin = st.saved.shared.use_bin;
    st.clock.delete(phone, &id, bin);
    st.undo = if bin { vec![id] } else { vec![] };
    win.set_message(w("clk_moved_to_bin").into());
    win.set_can_undo(bin);
    refresh(win, st, phone);
    true
}

/// A choice made for phase 2 (the interval timer's parts). True when it was one of these.
pub(crate) fn chose(
    win: &ClockWindow,
    st: &mut St,
    phone: &dyn AppPhone,
    what: &str,
    v: &str,
) -> bool {
    if !matches!(what, "interval_work" | "interval_rest" | "interval_rounds") {
        return false;
    }
    if let Ok(n) = v.parse::<i64>() {
        let _ = st.clock.settings.set(what, &serde_json::json!(n));
        st.clock.save_settings(phone);
    }
    show_timer(win, st, phone);
    true
}
