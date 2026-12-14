//! Share with someone (0.20.4's `ClockShare`): an alarm, a world clock or a saved timer given once to someone
//! else's Clock (a Send once QR code, over Wi-Fi, or as plain words). The JSON is 0.20.4's, so old and new phones
//! share both ways. What's given is the thing itself, never this phone's own: no sound, no group, no Home Assistant
//! scene.

use jiff::tz::TimeZone;
use jiff::Timestamp;
use serde_json::{Map, Value};

use crate::data::new_items;
use crate::format::time_text;
use crate::record::{Item, Record};
use crate::words::{fill, w};

/// What's given of a record: a new id (the other phone's own), and nothing about this phone. `None` for things
/// that aren't shared (groups, saved times, settings).
pub fn given(r: &Record, new_id: &str, now_ms: i64) -> Option<Record> {
    let item = match &r.item {
        Item::Alarm(a) => {
            let mut a = a.clone();
            a.sound.clear();
            a.sound_name.clear();
            a.group.clear();
            a.scene.clear();
            a.scene_name.clear();
            a.on = true;
            a.set_at = now_ms;
            a.skip_until = 0;
            Item::Alarm(a)
        }
        Item::City(c) => {
            let mut c = c.clone();
            c.order = 0;
            Item::City(c)
        }
        Item::Timer(t) => {
            let mut t = t.clone();
            t.sound.clear();
            t.sound_name.clear();
            Item::Timer(t)
        }
        _ => return None,
    };
    Some(Record::new(new_id, item))
}

/// The text another Clock reads back: `{"app":"clock","v":1,"shared":true,"items":[…]}`. `new_id` makes each
/// given thing's id.
pub fn payload(records: &[Record], mut new_id: impl FnMut() -> String, now_ms: i64) -> Value {
    let items: Vec<Value> = records
        .iter()
        .filter_map(|r| given(r, &new_id(), now_ms))
        .map(|r| r.to_json(false))
        .collect();
    let mut o = Map::new();
    o.insert("app".into(), Value::from("clock"));
    o.insert("v".into(), Value::from(1));
    o.insert("shared".into(), Value::from(true));
    o.insert("items".into(), Value::Array(items));
    Value::Object(o)
}

/// Whether `text` is something [`payload`] made (scanned from another phone's code).
pub fn is_shared(text: &str) -> bool {
    if text.len() > crate::data::MAX_IMPORT_BYTES {
        return false;
    }
    serde_json::from_str::<Value>(text.trim()).is_ok_and(|v| {
        v.get("app").and_then(Value::as_str) == Some("clock")
            && v.get("items").is_some_and(Value::is_array)
    })
}

/// What someone shared, read here: the new things (each checked; anything already here left out). `None` if it
/// isn't something Clock shared.
pub fn read(text: &str, existing: &[Record], now_ms: i64) -> Option<Vec<Record>> {
    if !is_shared(text) {
        return None;
    }
    let v: Value = serde_json::from_str(text.trim()).ok()?;
    Some(new_items(v.as_object()?, existing, now_ms))
}

/// What reading it says: "Added 1 alarms, timers and cities", or "That's already in your Clock."
pub fn read_words(added: usize) -> String {
    if added == 0 {
        w("clk_share_already_here")
    } else {
        fill("clk_imported", &[&added.to_string()])
    }
}

/// The same in words, for the share sheet: "Alarm: 6:30 am, Weekdays · Work", "World clock: London (11 h
/// behind)", "Timer: Eggs, 7 min 0 s".
pub fn words(records: &[Record], tz: &TimeZone, now_ms: i64, h24: bool) -> String {
    let now = Timestamp::from_millisecond(now_ms).unwrap_or(Timestamp::UNIX_EPOCH);
    records
        .iter()
        .map(|r| match &r.item {
            Item::Alarm(a) => {
                let mut on = a.clone();
                on.on = true;
                let mut days = crate::schedule::days_text(&on, now_ms, tz);
                if !a.label.trim().is_empty() {
                    days.push_str(" · ");
                    days.push_str(&a.label);
                }
                fill(
                    "clk_share_alarm_words",
                    &[&time_text(a.hour, a.minute, h24), &days],
                )
            }
            Item::City(c) => {
                let off = crate::world::zone(&c.zone)
                    .map(|there| crate::world::offset_text(tz, &there, now))
                    .unwrap_or_default();
                fill("clk_share_city_words", &[&c.name, &off])
            }
            Item::Timer(t) => {
                let name = if t.label.trim().is_empty() {
                    w("clk_timer")
                } else {
                    t.label.clone()
                };
                fill(
                    "clk_share_timer_words",
                    &[
                        &name,
                        &(t.seconds / 60).to_string(),
                        &(t.seconds % 60).to_string(),
                    ],
                )
            }
            _ => String::new(),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::{Alarm, City, Group, TimerPreset};
    use serde_json::json;

    fn alarm() -> Record {
        let mut a = Alarm::new(5);
        a.hour = 6;
        a.minute = 30;
        a.days = (1..=5).collect();
        a.label = "Work".into();
        a.sound = "content://media/12".into();
        a.sound_name = "Bell".into();
        a.group = "g1".into();
        a.scene = "scene.wake_up".into();
        a.scene_name = "Wake up".into();
        a.on = false;
        a.skip_until = 99;
        a.challenge = "type".into();
        Record::new("mine", Item::Alarm(a))
    }

    #[test]
    fn never_the_sound_group_or_scene() {
        let mut n = 0;
        let p = payload(
            &[alarm()],
            || {
                n += 1;
                format!("new{n}")
            },
            1_000,
        );
        assert_eq!(p.get("shared"), Some(&json!(true)));
        let item = p
            .get("items")
            .and_then(|i| i.get(0))
            .cloned()
            .unwrap_or_default();
        assert_eq!(item.get("id"), Some(&json!("new1")));
        for k in ["sound", "soundName", "group", "scene", "sceneName"] {
            assert_eq!(item.get(k), Some(&json!("")), "{k}");
        }
        assert_eq!(item.get("on"), Some(&json!(true)));
        assert_eq!(item.get("setAt"), Some(&json!(1_000)));
        assert_eq!(item.get("skipUntil"), Some(&json!(0)));
        assert_eq!(item.get("challenge"), Some(&json!("type")));
        assert_eq!(item.get("label"), Some(&json!("Work")));
        assert!(item.get("rev").is_none());
        let g = Record::new(
            "g",
            Item::Group(Group {
                name: "Work".into(),
                on: true,
                order: 0,
                extra: Map::new(),
            }),
        );
        assert_eq!(given(&g, "x", 0), None);
    }

    #[test]
    fn both_ways_with_0_20_4() {
        // a code made by 0.20.4's ClockShare (its JSON writes "/" as "\/")
        let old = r#"{"app":"clock","v":1,"shared":true,"items":[{"kind":"city","zone":"Europe\/London","name":"London","order":0,"id":"9f1c"},{"kind":"alarm","hour":6,"minute":30,"days":[1,2,3,4,5],"label":"Work","on":true,"sound":"","soundName":"","vibrate":true,"snooze":0,"setAt":1765053000000,"skipUntil":0,"type":"wake","sleepMinutes":480,"bedtime":true,"date":"","group":"","challenge":"type","awake":"default","readout":"default","holidays":false,"lights":true,"pattern":"","scene":"","sceneName":"","id":"77ab"}]}"#;
        assert!(is_shared(old));
        let got = read(old, &[], 0).unwrap_or_default();
        assert_eq!(got.len(), 2);
        assert!(
            matches!(got.get(1).map(|r| &r.item), Some(Item::Alarm(a)) if a.is_wake() && a.hour == 6)
        );
        // and ours, read the same way 0.20.4 reads it: what's given round-trips exactly
        let mut n = 0;
        let p = payload(
            &got,
            || {
                n += 1;
                format!("x{n}")
            },
            1_765_053_000_000,
        )
        .to_string();
        let back = read(&p, &[], 0).unwrap_or_default();
        assert_eq!(back.len(), 2);
        let old_v: Value = serde_json::from_str(old).unwrap_or_default();
        let new_v: Value = serde_json::from_str(&p).unwrap_or_default();
        let strip = |v: &Value| -> Vec<Value> {
            v.get("items")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .map(|i| {
                            let mut i = i.clone();
                            if let Some(o) = i.as_object_mut() {
                                o.remove("id");
                            }
                            i
                        })
                        .collect()
                })
                .unwrap_or_default()
        };
        assert_eq!(strip(&old_v), strip(&new_v));
        // already here: nothing new
        assert_eq!(read(old, &got, 0).map(|v| v.len()), Some(0));
        assert_eq!(read_words(0), "That's already in your Clock.");
        assert_eq!(read_words(2), "Added 2 alarms, timers and cities");
        assert!(!is_shared("{\"app\":\"notes\",\"items\":[]}"));
        assert!(!is_shared("hello"));
        assert_eq!(read("hello", &[], 0), None);
    }

    #[test]
    fn as_plain_words() {
        let tz = crate::world::zone("Australia/Sydney").unwrap_or(TimeZone::UTC);
        let now = 1_797_206_400_000; // 14 December 2026, 11 am in Sydney
        let city = Record::new(
            "c",
            Item::City(City {
                zone: "Europe/London".into(),
                name: "London".into(),
                order: 3,
                extra: Map::new(),
            }),
        );
        let timer = Record::new("t", Item::Timer(TimerPreset::new(420, "Eggs", 0)));
        let plain = Record::new("p", Item::Timer(TimerPreset::new(90, " ", 0)));
        assert_eq!(
            words(&[alarm(), city, timer, plain], &tz, now, false),
            "Alarm: 6:30 am, Weekdays · Work\nWorld clock: London (11 h behind)\nTimer: Eggs, 7 min 0 s\nTimer: Timer, 1 min 30 s"
        );
    }
}
