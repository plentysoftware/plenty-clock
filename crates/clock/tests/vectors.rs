//! Test vectors: Plenty Clock 0.20.4's own export files (made the way its `ClockData.export` writes them, with
//! Android's JSON layout, "/" written as "\/"), read here, and written back out exactly as 0.20.4 writes them, so
//! files go both ways between the old app and the new.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use clock::data::{export, import};
use clock::record::{Item, Kind, Record};
use clock::settings::Settings;

const NOW: i64 = 1_797_206_400_000;
const FILE_0_20_4: &str = include_str!("vectors/plenty-clock-2026-12-14-0930.json");
const FILE_OLD: &str = include_str!("vectors/plenty-clock-2025-06-01-0700-old.json");

fn read(text: &str) -> (Vec<Record>, Settings) {
    let got = import(text.as_bytes(), &[], NOW).expect("a Plenty Clock file");
    let mut s = Settings::new();
    s.apply(&got.settings.unwrap_or_default());
    (got.added, s)
}

#[test]
fn a_0_20_4_file_comes_in_whole() {
    let got = import(FILE_0_20_4.as_bytes(), &[], NOW).unwrap();
    assert_eq!(got.words(), "Added 16 alarms, timers and cities");
    let (records, s) = read(FILE_0_20_4);
    let count = |k: Kind| records.iter().filter(|r| r.kind() == k).count();
    assert_eq!(
        [
            Kind::Alarm,
            Kind::Timer,
            Kind::City,
            Kind::Group,
            Kind::Laps
        ]
        .map(count),
        [5, 5, 3, 2, 1]
    );
    let work = records
        .iter()
        .find(|r| r.id == "a1b2c3:alarm-work")
        .unwrap();
    let Item::Alarm(a) = &work.item else { panic!() };
    assert!(a.is_wake());
    assert_eq!(
        (a.hour, a.minute, a.sleep_minutes, a.snooze),
        (6, 0, 510, 9)
    );
    assert_eq!(
        a.days.iter().copied().collect::<Vec<_>>(),
        vec![1, 2, 3, 4, 5]
    );
    assert_eq!(a.sound, "content://media/internal/audio/media/12");
    assert_eq!(a.group, "a1b2c3:g-work");
    assert_eq!(
        (a.challenge.as_str(), a.readout.as_str(), a.pattern.as_str()),
        ("type", "on", "heartbeat")
    );
    assert_eq!(
        (a.scene.as_str(), a.scene_name.as_str()),
        ("scene.wake_up", "Wake up")
    );
    assert!(a.holidays);
    assert!(records.iter().all(|r| r.rev == 0 && r.dirty && !r.deleted));
    // the settings
    assert_eq!(s.int("snooze"), 9);
    assert_eq!(s.int("snooze_limit"), 3);
    assert!(s.bool("snooze_shorter"));
    assert!(!s.bool("louder"));
    assert_eq!(s.text("paused_until"), "2027-01-02");
    assert_eq!(s.text("ha_lights"), "light.bedroom,scene.sunrise");
    assert_eq!(
        s.text("weather_place"),
        "Canberra, Australian Capital Territory, Australia"
    );
    assert_eq!(s.vibration(), clock::vibes::Vibe::Heartbeat);
}

#[test]
fn written_back_exactly_as_0_20_4_writes_it() {
    let (records, s) = read(FILE_0_20_4);
    let e = export(
        &records,
        &s,
        jiff::civil::date(2026, 12, 14).at(9, 30, 0, 0),
    );
    assert_eq!(e.file_name, "plenty-clock-2026-12-14-0930.json");
    // the same text, but for 0.20.4 writing "/" as "\/" (both read the same everywhere)
    assert_eq!(e.text, FILE_0_20_4.replace("\\/", "/"));
    // and what's written reads back the same
    let (again, s2) = read(&e.text);
    assert_eq!(again, records);
    assert_eq!(s2, s);
}

#[test]
fn bringing_it_in_twice_adds_nothing() {
    let (records, _) = read(FILE_0_20_4);
    let again = import(FILE_0_20_4.as_bytes(), &records, NOW).unwrap();
    assert!(again.added.is_empty());
    assert_eq!(again.words(), "Added 0 alarms, timers and cities");
}

#[test]
fn an_older_file_reads_with_the_defaults() {
    let (records, s) = read(FILE_OLD);
    assert_eq!(records.len(), 3);
    let Item::Alarm(a) = &records[0].item else {
        panic!()
    };
    assert_eq!(a.kind, "standard");
    assert_eq!(a.challenge, "default");
    assert_eq!(a.sleep_minutes, 480);
    assert!(a.bedtime && a.lights);
    let Item::Timer(t) = &records[1].item else {
        panic!()
    };
    assert_eq!((t.seconds, t.order, t.repeat), (600, 0, false));
    let Item::City(c) = &records[2].item else {
        panic!()
    };
    assert_eq!(c.zone, "Asia/Tokyo");
    // "pattern" isn't a setting any more (0.20.1 renamed it), so it isn't taken from a file
    assert_eq!(s.int("snooze"), 5);
    assert_eq!(s.text("vibration"), "pulse");
    // written out the new way, every field 0.20.4 reads is there
    let e = export(
        &records,
        &s,
        jiff::civil::date(2026, 12, 14).at(9, 30, 0, 0),
    );
    let v: serde_json::Value = serde_json::from_str(&e.text).unwrap();
    let alarm = &v["items"][0];
    for k in [
        "kind",
        "hour",
        "minute",
        "days",
        "label",
        "on",
        "sound",
        "soundName",
        "vibrate",
        "snooze",
        "setAt",
        "skipUntil",
        "type",
        "sleepMinutes",
        "bedtime",
        "date",
        "group",
        "challenge",
        "awake",
        "readout",
        "holidays",
        "lights",
        "pattern",
        "scene",
        "sceneName",
        "id",
    ] {
        assert!(alarm.get(k).is_some(), "{k}");
    }
    assert_eq!(v["app"], "clock");
    assert_eq!(v["v"], 1);
    assert_eq!(v["settings"], serde_json::json!({"snooze": 5}));
}

#[test]
fn not_a_clock_file() {
    for bad in ["", "{\"app\":\"clock\"}", "[]", "{\"items\":{}}", "plenty"] {
        let e = import(bad.as_bytes(), &[], NOW).unwrap_err();
        assert_eq!(e.words(), "That isn't a Plenty Clock file.");
    }
}
