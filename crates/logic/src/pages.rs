//! Clock's own Settings pages, built as plenty-ui's shared Settings draws them (the handover's §8): the "Clock"
//! section on the main page, Alarms (§8.2) and Ringing (§8.3) with every row working, Waking up, Timer and stopwatch,
//! World and Nightstand with their switches and choices, Home Assistant (a later phase), Notifications (§8.11) and
//! Permissions (§8.12). Every key is 0.20.4's.

use clock::settings::Settings;
use clock::vibes::Vibe;
use plenty_ui::settings::{
    always_on, make, permissions_grouped, Need, NeedGroup, Page, Row, Section, Value,
};

use crate::keep::Clock;
use crate::phone::Phone;
use crate::{count, fill, w};

/// Clock's pages, by id.
pub mod ids {
    /// Alarms.
    pub const ALARMS: &str = "clk_alarms";
    /// Ringing.
    pub const RINGING: &str = "clk_ringing";
    /// Waking up.
    pub const WAKING: &str = "clk_waking";
    /// Timer and stopwatch.
    pub const TIMERS: &str = "clk_timers";
    /// World.
    pub const WORLD: &str = "clk_world";
    /// Nightstand.
    pub const NIGHTSTAND: &str = "clk_nightstand";
    /// Home Assistant.
    pub const HA: &str = "clk_ha";
    /// Morning read-out (under Waking up).
    pub const READOUT: &str = "clk_readout_page";
}

/// The "Clock" section on the main page, with today's icons.
pub fn main_section() -> Section {
    make::section(
        Some(&w("clk_section_clock")),
        vec![
            make::opens(&w("clk_alarms"), "clk_alarm", ids::ALARMS),
            make::opens(&w("clk_ringing"), "clk_bell", ids::RINGING),
            make::opens(&w("clk_section_waking"), "clk_sun", ids::WAKING),
            make::opens(&w("clk_timer_and_stopwatch"), "clk_timer", ids::TIMERS),
            make::opens(&w("clk_world"), "clk_world", ids::WORLD),
            make::opens(&w("clk_nightstand"), "clk_moon", ids::NIGHTSTAND),
            make::opens(&w("clk_home_assistant"), "clk_home", ids::HA),
        ],
    )
}

fn mins(n: i64) -> String {
    fill("clk_min", &[&n.to_string()])
}

fn choice(
    s: &Settings,
    title: &str,
    info: Option<&str>,
    key: &'static str,
    options: Vec<(Value, String)>,
) -> Row {
    let chosen = match s.get(key) {
        Some(serde_json::Value::String(t)) => Value::Text(t),
        Some(serde_json::Value::Bool(b)) => Value::Bool(b),
        Some(v) => Value::Int(v.as_i64().unwrap_or(0)),
        None => Value::Int(0),
    };
    let info = info.map(w);
    make::choice(&w(title), info.as_deref(), key, options, chosen)
}

fn toggle(s: &Settings, title: &str, info: Option<&str>, key: &'static str) -> Row {
    let info = info.map(w);
    make::toggle(&w(title), info.as_deref(), key, s.bool(key), None)
}

fn ints(list: &[i64], name: impl Fn(i64) -> String) -> Vec<(Value, String)> {
    list.iter().map(|n| (Value::Int(*n), name(*n))).collect()
}

fn texts(list: &[(&str, &str)]) -> Vec<(Value, String)> {
    list.iter()
        .map(|(v, k)| (Value::Text((*v).to_string()), w(k)))
        .collect()
}

/// The alarm sound's name, as Settings shows it.
pub fn sound_name(s: &Settings) -> String {
    let n = s.text("alarm_sound_name");
    if s.text("alarm_sound").is_empty() || n.trim().is_empty() {
        w("clk_default_sound")
    } else {
        n
    }
}

/// The vibration patterns, as a choice's options.
pub fn vibe_options() -> Vec<(Value, String)> {
    Vibe::ALL
        .iter()
        .map(|v| (Value::Text(v.key().into()), v.name()))
        .collect()
}

/// Settings › Alarms (§8.2).
pub fn alarms(clock: &Clock) -> Page {
    let s = &clock.settings;
    let paused = s.text("paused_until");
    let paused_value = clock::record::parse_date(&paused)
        .map(|d| {
            format!(
                "{} {} {}",
                w("clk_until"),
                d.day(),
                clock::format::month_full(d.month())
            )
        })
        .unwrap_or_else(|| w("clk_not_paused"));
    let holidays = s.text("holidays_name");
    make::page(
        ids::ALARMS,
        &w("clk_alarms"),
        &w("clk_alarms_desc"),
        vec![
            make::section(
                Some(&w("clk_when_it_rings")),
                vec![
                    make::action(
                        &w("clk_sound"),
                        Some(&w("clk_sound_info")),
                        "clk_alarm_sound",
                        Some(&sound_name(s)),
                        false,
                    ),
                    toggle(s, "clk_louder", Some("clk_louder_info"), "louder"),
                    choice(
                        s,
                        "clk_vibration_pattern",
                        Some("clk_vibration_pattern_info"),
                        "vibration",
                        vibe_options(),
                    ),
                    choice(
                        s,
                        "clk_silence_after",
                        Some("clk_silence_after_info"),
                        "silence_after",
                        {
                            let mut o = ints(&[5, 10, 15, 20, 30], mins);
                            o.push((Value::Int(0), w("clk_never")));
                            o
                        },
                    ),
                ],
            ),
            make::section(
                Some(&w("clk_snooze")),
                vec![
                    choice(
                        s,
                        "clk_snooze_length",
                        None,
                        "snooze",
                        ints(&[1, 3, 5, 7, 9, 10, 15, 20, 30], mins),
                    ),
                    choice(
                        s,
                        "clk_snooze_limit",
                        Some("clk_snooze_limit_info"),
                        "snooze_limit",
                        {
                            let mut o = vec![(Value::Int(0), w("clk_no_limit"))];
                            o.extend(ints(&[1, 2, 3, 5, 10], |n| count("clk_snoozes", n)));
                            o
                        },
                    ),
                    toggle(
                        s,
                        "clk_snooze_shorter",
                        Some("clk_snooze_shorter_info"),
                        "snooze_shorter",
                    ),
                ],
            ),
            make::section(
                Some(&w("clk_skipping")),
                vec![
                    make::action(
                        &w("clk_holidays_calendar"),
                        Some(&w("clk_holidays_calendar_info")),
                        "clk_holidays",
                        Some(&if holidays.trim().is_empty() {
                            w("clk_none")
                        } else {
                            holidays
                        }),
                        false,
                    ),
                    make::action(
                        &w("clk_pause_row"),
                        Some(&w("clk_paused_info")),
                        "clk_paused",
                        Some(&paused_value),
                        false,
                    ),
                ],
            ),
            make::section(
                Some(&w("clk_on_alarms_tab")),
                vec![toggle(
                    s,
                    "clk_next_event",
                    Some("clk_next_event_info"),
                    "next_event",
                )],
            ),
        ],
    )
}

/// Settings › Ringing (§8.3).
pub fn ringing(clock: &Clock) -> Page {
    let s = &clock.settings;
    make::page(
        ids::RINGING,
        &w("clk_ringing"),
        &w("clk_ringing_desc"),
        vec![
            make::section(
                Some(&w("clk_ringing_screen")),
                vec![
                    choice(
                        s,
                        "clk_stop_by",
                        Some("clk_stop_by_info"),
                        "stop_by",
                        texts(&[("swipe", "clk_stop_by_swipe"), ("tap", "clk_stop_by_tap")]),
                    ),
                    toggle(
                        s,
                        "clk_big_ringing",
                        Some("clk_big_ringing_info"),
                        "big_ringing",
                    ),
                ],
            ),
            make::section(
                Some(&w("clk_without_looking")),
                vec![
                    choice(
                        s,
                        "clk_volume_buttons",
                        Some("clk_volume_buttons_info"),
                        "volume_buttons",
                        texts(&[
                            ("snooze", "clk_snooze"),
                            ("stop", "clk_stop"),
                            ("volume", "clk_change_volume"),
                        ]),
                    ),
                    choice(
                        s,
                        "clk_flip",
                        Some("clk_flip_info"),
                        "flip",
                        texts(&[
                            ("off", "clk_off"),
                            ("snooze", "clk_snooze"),
                            ("stop", "clk_stop"),
                        ]),
                    ),
                    choice(
                        s,
                        "clk_shake_snooze",
                        Some("clk_shake_snooze_info"),
                        "shake",
                        texts(&[("off", "clk_off"), ("snooze", "clk_snooze")]),
                    ),
                ],
            ),
        ],
    )
}

/// Settings › Waking up (§8.4): its switches and choices are kept now; Prove you're awake, Are you awake? and the
/// read-out ring in a later phase.
pub fn waking(clock: &Clock) -> Page {
    let s = &clock.settings;
    let mut first = vec![choice(
        s,
        "clk_challenge",
        Some("clk_challenge_info"),
        "challenge",
        texts(&[
            ("off", "clk_off"),
            ("type", "clk_challenge_type"),
            ("shake", "clk_challenge_shake"),
        ]),
    )];
    if s.text("challenge") == "shake" {
        first.push(choice(
            s,
            "clk_shakes_needed",
            None,
            "shakes",
            ints(&[5, 10, 20, 30, 50, 75, 100], |n| n.to_string()),
        ));
    }
    let mut after = vec![toggle(s, "clk_awake_check", None, "awake_check")];
    if s.bool("awake_check") {
        after.push(choice(
            s,
            "clk_awake_after",
            None,
            "awake_minutes",
            ints(&[1, 2, 3, 5, 10, 15, 30], mins),
        ));
    }
    after.push(Row::Page {
        title: w("clk_readout"),
        icon: "clk_sun",
        page: ids::READOUT.into(),
        summary: Some(w(if s.bool("readout") {
            "clk_on_title"
        } else {
            "clk_off"
        })),
    });
    make::page(
        ids::WAKING,
        &w("clk_section_waking"),
        &w("clk_waking_desc"),
        vec![
            make::section(Some(&w("clk_challenge")), first),
            make::section(Some(&w("clk_after_it_rings")), after),
            make::section(None, vec![make::note(&w("clk_waking_note"))]),
        ],
    )
}

/// Settings › Timer and stopwatch (§8.6).
pub fn timers(clock: &Clock) -> Page {
    let s = &clock.settings;
    make::page(
        ids::TIMERS,
        &w("clk_timer_and_stopwatch"),
        &w("clk_timers_desc"),
        vec![
            make::section(
                None,
                vec![
                    make::action(
                        &w("clk_timer_sound"),
                        None,
                        "clk_timer_sound",
                        Some(&timer_sound_name(s)),
                        false,
                    ),
                    toggle(
                        s,
                        "clk_keep_screen_on",
                        Some("clk_keep_screen_on_info"),
                        "keep_screen_on",
                    ),
                ],
            ),
            make::section(None, vec![make::note(&w("clk_timers_note"))]),
        ],
    )
}

/// The timer sound's name (this phone's own; never Plenty Music).
pub fn timer_sound_name(s: &Settings) -> String {
    let name = s.text("timer_sound_name");
    if s.text("timer_sound").is_empty() || name.trim().is_empty() {
        w("clk_default_sound")
    } else {
        name
    }
}

/// Settings › Waking up › Morning read-out (§8.5). `voice` is the chosen voice's words.
pub fn readout(clock: &Clock, voice: &str) -> Page {
    let s = &clock.settings;
    let place = s.text("weather_place");
    let name = s.text("readout_name");
    make::page(
        ids::READOUT,
        &w("clk_readout"),
        &w("clk_readout_desc"),
        vec![
            make::section(
                Some(&w("clk_readout")),
                vec![
                    toggle(s, "clk_readout_on", Some("clk_readout_on_info"), "readout"),
                    make::action(&w("clk_readout_try"), None, "clk_readout_try", None, false),
                ],
            ),
            make::section(
                Some(&w("clk_readout_what")),
                vec![
                    toggle(s, "clk_ro_part_date", None, "readout_date"),
                    toggle(
                        s,
                        "clk_ro_part_weather",
                        Some("clk_ro_part_weather_info"),
                        "readout_weather",
                    ),
                    make::action(
                        &w("clk_weather_place"),
                        Some(&w("clk_weather_place_info")),
                        "clk_weather_place",
                        Some(&if place.trim().is_empty() {
                            w("clk_weather_place_none")
                        } else {
                            place
                        }),
                        false,
                    ),
                    toggle(
                        s,
                        "clk_ro_part_events",
                        Some("clk_ro_part_events_info"),
                        "readout_events",
                    ),
                    toggle(
                        s,
                        "clk_ro_part_todos",
                        Some("clk_ro_part_todos_info"),
                        "readout_todos",
                    ),
                    toggle(s, "clk_ro_part_alarms", None, "readout_alarms"),
                    toggle(
                        s,
                        "clk_ro_part_quote",
                        Some("clk_ro_part_quote_info"),
                        "readout_quote",
                    ),
                ],
            ),
            make::section(
                Some(&w("clk_readout_voice_section")),
                vec![
                    make::action(
                        &w("clk_readout_name"),
                        Some(&w("clk_readout_name_info")),
                        "clk_readout_name",
                        Some(&if name.trim().is_empty() {
                            w("clk_none")
                        } else {
                            name
                        }),
                        false,
                    ),
                    make::action(
                        &w("clk_readout_voice"),
                        Some(&w("clk_readout_voice_info")),
                        "clk_readout_voice",
                        Some(voice),
                        false,
                    ),
                    choice(
                        s,
                        "clk_readout_speed",
                        None,
                        "readout_speed",
                        ints(&[50, 75, 85, 95, 100, 110, 125, 150, 175, 200], |n| {
                            format!("{n}%")
                        }),
                    ),
                    make::action(
                        &w("clk_readout_more_voices"),
                        Some(&w("clk_readout_more_voices_info")),
                        "clk_readout_more_voices",
                        None,
                        false,
                    ),
                ],
            ),
        ],
    )
}

/// Settings › World (§8.7).
pub fn world(clock: &Clock) -> Page {
    let s = &clock.settings;
    make::page(
        ids::WORLD,
        &w("clk_world"),
        &w("clk_world_desc"),
        vec![make::section(
            None,
            vec![toggle(
                s,
                "clk_home_city",
                Some("clk_home_city_info"),
                "home_city",
            )],
        )],
    )
}

/// Settings › Nightstand (§8.8).
pub fn nightstand(clock: &Clock) -> Page {
    let s = &clock.settings;
    make::page(
        ids::NIGHTSTAND,
        &w("clk_nightstand"),
        &w("clk_nightstand_desc"),
        vec![make::section(
            None,
            vec![
                make::action(
                    &w("clk_nightstand_open"),
                    None,
                    "clk_nightstand_open",
                    None,
                    false,
                ),
                toggle(s, "clk_night_red", Some("clk_night_red_info"), "night_red"),
                choice(
                    s,
                    "clk_night_bright",
                    None,
                    "night_bright",
                    ints(&[5, 10, 20, 30, 50, 75, 100], |n| format!("{n}%")),
                ),
                toggle(s, "clk_night_seconds", None, "night_seconds"),
                make::action(
                    &w("clk_screen_saver"),
                    Some(&w("clk_screen_saver_info")),
                    "clk_screen_saver",
                    None,
                    false,
                ),
            ],
        )],
    )
}

/// Settings › Home Assistant (§8.9): how Clock connects (Off, through Plenty Connect, or straight with an address
/// and a sealed token), Test the connection, the wake-up lights and when they start, and alarm events. `token` says
/// whether a token is kept (it's never shown).
pub fn home_assistant(clock: &Clock, token: bool) -> Page {
    let s = &clock.settings;
    let mode = s.text("ha");
    let mut conn = vec![choice(
        s,
        "clk_ha_how",
        Some("clk_ha_how_info"),
        "ha",
        texts(&[
            ("off", "clk_off"),
            ("server", "clk_ha_via_server"),
            ("direct", "clk_ha_direct"),
        ]),
    )];
    if mode == "direct" {
        let address = s.text("ha_address");
        conn.push(make::action(
            &w("clk_ha_address"),
            Some(&w("clk_ha_address_info")),
            "clk_ha_address",
            Some(&if address.is_empty() {
                w("clk_none")
            } else {
                address
            }),
            false,
        ));
        conn.push(make::action(
            &w("clk_ha_token"),
            Some(&w("clk_ha_token_info")),
            "clk_ha_token",
            Some(&if token {
                w("clk_ha_token_saved")
            } else {
                w("clk_none")
            }),
            false,
        ));
        conn.push(make::note(&w("clk_ha_address_note")));
    }
    if mode != "off" {
        conn.push(make::action(
            &w("clk_ha_test"),
            None,
            "clk_ha_test",
            None,
            false,
        ));
    }
    let mut sections = vec![make::section(Some(&w("clk_ha_connection")), conn)];
    if mode != "off" {
        let lights = crate::ha::lights(s);
        sections.push(make::section(
            Some(&w("clk_ha_scenes")),
            vec![make::note(&w("clk_ha_scenes_note"))],
        ));
        sections.push(make::section(
            Some(&w("clk_wake_lights")),
            vec![
                make::action(
                    &w("clk_wake_lights_which"),
                    Some(&w("clk_wake_lights_which_info")),
                    "clk_ha_lights",
                    Some(&if lights.is_empty() {
                        w("clk_none")
                    } else {
                        lights.join(", ")
                    }),
                    false,
                ),
                choice(
                    s,
                    "clk_wake_lights_start",
                    None,
                    "ha_lead",
                    ints(&[1, 5, 10, 15, 20, 30, 45, 60, 90, 120], |n| {
                        crate::fill("clk_min_before", &[&n.to_string()])
                    }),
                ),
            ],
        ));
        sections.push(make::section(
            Some(&w("clk_ha_automations")),
            vec![
                toggle(s, "clk_ha_events", Some("clk_ha_events_info"), "ha_events"),
                make::note(&w("clk_ha_note")),
            ],
        ));
    }
    make::page(
        ids::HA,
        &w("clk_home_assistant"),
        &w("clk_ha_desc"),
        sections,
    )
}

/// The channels a person can turn off on Notifications (all but ringing), with their switches' keys.
pub const CHANNEL_ROWS: [(&str, &str, &str); 6] = [
    ("clk_ch_timers", "timers", "clk_channel_timers"),
    ("clk_ch_upcoming", "upcoming", "clk_channel_upcoming"),
    ("clk_ch_bedtime", "bedtime", "clk_channel_bedtime"),
    ("clk_ch_missed", "missed", "clk_channel_missed"),
    ("clk_ch_intervals", "intervals", "clk_channel_intervals"),
    ("clk_ch_readout", "readout", "clk_channel_readout"),
];

/// Settings › Notifications (§8.11): Before an alarm, then what Clock tells you about (ringing Always on, each
/// kind's switch opening Android's page for it, since only Android turns a kind off), then Android's own page.
pub fn notifications(phone: &dyn Phone, clock: &Clock) -> Page {
    let s = &clock.settings;
    let mut kinds = vec![always_on(
        &w("clk_channel_ringing"),
        &w("clk_ringing_always_info"),
    )];
    for (key, ch, title) in CHANNEL_ROWS {
        kinds.push(make::toggle(
            &w(title),
            None,
            key,
            !phone.channel_blocked(ch),
            None,
        ));
    }
    let before = vec![
        choice(
            s,
            "clk_upcoming_notice",
            Some("clk_upcoming_notice_info"),
            "upcoming",
            {
                let mut o = vec![(Value::Int(0), w("clk_off"))];
                o.push((Value::Int(30), mins(30)));
                o.extend(ints(&[60, 120, 180], |n| {
                    fill("clk_hours", &[&(n / 60).to_string()])
                }));
                o
            },
        ),
        choice(
            s,
            "clk_bedtime_when",
            Some("clk_bedtime_when_info"),
            "bedtime_lead",
            {
                let mut o = vec![(Value::Int(0), w("clk_at_bedtime"))];
                o.extend(ints(&[15, 30, 45, 60], |n| {
                    fill("clk_min_before", &[&n.to_string()])
                }));
                o
            },
        ),
    ];
    let mut p = plenty_ui::settings::notifications(
        vec![
            make::section(Some(&w("clk_before_an_alarm")), before),
            make::section(Some(&w("clk_what_clock_tells")), kinds),
        ],
        true,
    );
    p.description = w("plenty_notifications_desc");
    p
}

/// Settings › Permissions (§8.12): so alarms always ring, then the extras, the note, and Android's page.
pub fn permissions(phone: &dyn Phone, calendar: bool) -> Page {
    let need = |id: &'static str, title: &str, why: &str, allowed: bool| Need {
        id,
        title: w(title),
        why: w(why),
        allowed,
    };
    permissions_grouped(
        &[
            NeedGroup {
                label: w("clk_always_ring"),
                needs: vec![
                    need(
                        "notifications",
                        "clk_perm_notifications",
                        "clk_perm_notifications_why",
                        phone.notifications_allowed() && !phone.channel_blocked("ringing"),
                    ),
                    need(
                        "full_screen",
                        "clk_perm_lock_screen",
                        "clk_perm_full_screen_why",
                        phone.full_screen_allowed(),
                    ),
                    need(
                        "exact_alarms",
                        "clk_exact_alarms",
                        "clk_perm_exact_why",
                        phone.exact_allowed(),
                    ),
                    need(
                        "battery",
                        "clk_battery",
                        "clk_perm_battery_why",
                        !phone.battery_restricted(),
                    ),
                ],
            },
            NeedGroup {
                label: w("clk_for_extras"),
                needs: vec![need(
                    "calendar",
                    "clk_perm_calendar",
                    "clk_perm_calendar_why",
                    calendar,
                )],
            },
        ],
        Some(w("clk_perm_note")),
    )
}

/// Clock's own page, or None for Plenty Core to build it.
pub fn page(phone: &dyn Phone, clock: &Clock, id: &str, calendar: bool) -> Option<Page> {
    Some(match id {
        ids::ALARMS => alarms(clock),
        ids::RINGING => ringing(clock),
        ids::WAKING => waking(clock),
        ids::READOUT => readout(clock, &voice_words(&clock.settings.text("readout_voice"))),
        ids::TIMERS => timers(clock),
        ids::WORLD => world(clock),
        ids::NIGHTSTAND => nightstand(clock),
        ids::HA => home_assistant(clock, false),
        plenty_ui::settings::ids::NOTIFICATIONS => notifications(phone, clock),
        plenty_ui::settings::ids::PERMISSIONS => permissions(phone, calendar),
        _ => return None,
    })
}

/// A chosen voice's words ("The most natural one on the phone" for none chosen).
pub fn voice_words(voice: &str) -> String {
    if voice.trim().is_empty() {
        w("clk_readout_voice_best")
    } else {
        voice.to_string()
    }
}

/// A Settings value set on one of Clock's pages: kept (device storage) and the rings planned again. False when the
/// key isn't Clock's.
pub fn set(phone: &dyn Phone, clock: &mut Clock, key: &str, v: &Value) -> bool {
    if clock::settings::find(key).is_none() {
        return false;
    }
    let json = match v {
        Value::Bool(b) => serde_json::Value::from(*b),
        Value::Int(i) => serde_json::Value::from(*i),
        Value::Text(t) => serde_json::Value::from(t.clone()),
    };
    if clock.settings.set(key, &json).is_err() {
        phone.log("settings: a value was refused");
        return true;
    }
    clock.save_settings(phone);
    crate::plan::replan(phone, clock);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::Fake;

    #[test]
    fn alarms_and_ringing_pages_have_todays_rows_and_keys() {
        let dir = tempfile::tempdir().unwrap();
        let phone = Fake::new();
        let c = Clock::open(&phone, Some(dir.path()));
        let p = alarms(&c);
        let titles: Vec<&str> = p
            .sections
            .iter()
            .flat_map(|s| &s.rows)
            .map(Row::title)
            .collect();
        assert_eq!(
            titles,
            vec![
                "Sound",
                "Get louder slowly",
                "Vibration pattern",
                "Stop ringing after",
                "Snooze for",
                "Snooze limit",
                "Shorter each time",
                "Holidays calendar",
                "Paused",
                "Next calendar event"
            ]
        );
        let shown: Vec<String> = p
            .sections
            .iter()
            .flat_map(|s| &s.rows)
            .filter_map(|r| r.shown().map(str::to_string))
            .collect();
        assert_eq!(shown[0], "The phone's alarm sound");
        assert_eq!(shown[1], "Pulse");
        assert_eq!(shown[2], "10 min");
        assert_eq!(shown[4], "No limit");
        let r = ringing(&c);
        let keys: Vec<&str> = r
            .sections
            .iter()
            .flat_map(|s| &s.rows)
            .filter_map(|r| match r {
                Row::Choice { key, .. } | Row::Toggle { key, .. } => Some(*key),
                _ => None,
            })
            .collect();
        assert_eq!(
            keys,
            vec!["stop_by", "big_ringing", "volume_buttons", "flip", "shake"]
        );
        // every key a page sets is one of 0.20.4's
        for page in [
            alarms(&c),
            ringing(&c),
            waking(&c),
            timers(&c),
            world(&c),
            nightstand(&c),
        ] {
            for row in page.sections.iter().flat_map(|s| &s.rows) {
                if let Row::Choice { key, .. } | Row::Toggle { key, .. } = row {
                    assert!(clock::settings::find(key).is_some(), "{key}");
                }
            }
        }
    }

    #[test]
    fn a_setting_is_kept_and_plans_the_rings() {
        let dir = tempfile::tempdir().unwrap();
        let phone = Fake::new();
        let mut c = Clock::open(&phone, Some(dir.path()));
        let n = phone.plan_count();
        assert!(set(&phone, &mut c, "snooze", &Value::Int(15)));
        assert_eq!(phone.plan_count(), n + 1);
        assert_eq!(crate::keep::load_settings(&phone).int("snooze"), 15);
        assert!(set(&phone, &mut c, "flip", &Value::Text("stop".into())));
        assert!(
            !set(&phone, &mut c, "plenty_bold", &Value::Bool(true)),
            "not Clock's"
        );
        // refused values change nothing
        set(&phone, &mut c, "snooze", &Value::Int(999));
        assert_eq!(c.settings.int("snooze"), 15);
    }

    #[test]
    fn notifications_and_permissions() {
        let dir = tempfile::tempdir().unwrap();
        let phone = Fake::new();
        let c = Clock::open(&phone, Some(dir.path()));
        let n = notifications(&phone, &c);
        let fixed = n
            .sections
            .iter()
            .flat_map(|s| &s.rows)
            .find(|r| matches!(r, Row::Fixed { .. }))
            .unwrap();
        assert_eq!(fixed.shown(), Some("Always on"));
        phone.full_screen.set(false);
        let p = permissions(&phone, false);
        assert_eq!(
            p.sections[0].label.as_deref(),
            Some("So alarms always ring")
        );
        let rows: Vec<String> = p.sections[0]
            .rows
            .iter()
            .map(|r| r.shown().unwrap_or("").to_string())
            .collect();
        assert_eq!(rows, vec!["Allowed", "Not allowed", "Allowed", "Allowed"]);
    }
}
