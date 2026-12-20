//! The morning read-out (handover §8.5): after a wake-up alarm is stopped (if it's on), a good morning read aloud
//! through the shell's speech (the engine's sentences): the date, today's weather, today's calendar, to-dos due, the
//! next alarm and a thought for the day.
//!
//! Where each part comes from, on the phone where it can be:
//! - **Weather:** Plenty Weather's today (its shared list, behind `SHARE_TODAY`) when it shares one under a day old,
//!   else Open-Meteo (https only, and only once a place is chosen), fetched 20 minutes ahead and kept two hours.
//! - **Calendar:** the phone's calendars, with calendar access.
//! - **To-dos:** Plenty To Do's due list (behind `SHARE_TODAY`), when it shares one.

use clock::readout::{Event, Morning, NextAlarm, Todo, Weather};
use jiff::Timestamp;
use serde_json::{json, Value};

use crate::keep::Clock;
use crate::phone::Phone;
use crate::plan::tz;

/// The background job that fetches the weather ahead of an alarm.
pub const WEATHER_JOB: &str = "weather";
/// The background job that reads the morning out now (after a stop, or "Try it now"): away from the screen's and
/// Android's main thread, as it may fetch the weather.
pub const READOUT_JOB: &str = "readout";
/// The weather, as last fetched (device storage).
pub const WEATHER_FILE: &str = "clock-weather.json";
/// How long fetched weather is good for.
pub const WEATHER_KEEP_MS: i64 = 2 * 3_600_000;
/// Plenty Weather's today and Plenty To Do's due list (0.20.4's addresses).
pub const WEATHER_TODAY: &str = "content://org.plentysoftware.weather.today/today";
/// Plenty To Do's.
pub const TODO_TODAY: &str = "content://org.plentysoftware.todo.today/due";

/// The addresses to try, the test builds' first in a test build (0.20.4's rule).
pub fn addresses(phone: &dyn Phone, address: &str) -> Vec<String> {
    let mut out = Vec::new();
    if phone.debug_build() {
        out.push(address.replace(".today/", ".debug.today/"));
    }
    out.push(address.to_string());
    out
}

fn shared(phone: &dyn Phone, address: &str) -> Option<crate::phone::Rows> {
    addresses(phone, address)
        .into_iter()
        .find_map(|a| phone.read_shared(&a))
}

fn col<'a>(row: &'a [(String, String)], name: &str) -> Option<&'a str> {
    row.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
}

fn round(v: Option<&str>) -> Option<i64> {
    v.and_then(|s| s.trim().parse::<f64>().ok())
        .filter(|f| f.is_finite() && f.abs() < 1000.0)
        .map(|f| f.round() as i64)
}

/// Plenty Weather's today, if it shares one under a day old.
pub fn from_plenty_weather(phone: &dyn Phone) -> Option<Weather> {
    let rows = shared(phone, WEATHER_TODAY)?;
    let row = rows.first()?;
    let updated = col(row, "updated")
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(0);
    if updated > 0 && phone.now() - updated > 24 * 3_600_000 {
        return None;
    }
    let take =
        |s: Option<&str>, n: usize| -> String { s.unwrap_or("").trim().chars().take(n).collect() };
    let wx = Weather {
        place: take(col(row, "place"), 80),
        temp: round(col(row, "temp")),
        high: round(col(row, "high")),
        low: round(col(row, "low")),
        rain: round(col(row, "rain")).map(|r| r.clamp(0, 100)),
        summary: take(col(row, "summary"), 80),
        warning: Some(take(col(row, "warning"), 200)).filter(|w| !w.is_empty()),
    };
    (wx.temp.is_some() || wx.high.is_some()).then_some(wx)
}

/// Open-Meteo's forecast address for the chosen place (None until one is chosen).
pub fn open_meteo_url(clock: &Clock) -> Option<String> {
    let lat: f64 = clock.settings.text("weather_lat").parse().ok()?;
    let lon: f64 = clock.settings.text("weather_lon").parse().ok()?;
    let unit = if clock.state.fahrenheit {
        "&temperature_unit=fahrenheit"
    } else {
        ""
    };
    Some(format!(
        "https://api.open-meteo.com/v1/forecast?latitude={lat}&longitude={lon}&current=temperature_2m,weather_code\
         &daily=temperature_2m_max,temperature_2m_min,precipitation_probability_max&timezone=auto&forecast_days=1{unit}"
    ))
}

/// Open-Meteo's answer as today's weather.
pub fn parse_open_meteo(text: &str, place: &str) -> Option<Weather> {
    let v: Value = serde_json::from_str(text).ok()?;
    let num = |x: Option<&Value>| {
        x.and_then(Value::as_f64)
            .filter(|f| f.is_finite())
            .map(|f| f.round() as i64)
    };
    let daily = |k: &str| num(v.get("daily").and_then(|d| d.get(k)).and_then(|a| a.get(0)));
    let code = v
        .get("current")
        .and_then(|c| c.get("weather_code"))
        .and_then(Value::as_i64);
    let wx = Weather {
        place: place.split(',').next().unwrap_or("").trim().to_string(),
        temp: num(v.get("current").and_then(|c| c.get("temperature_2m"))),
        high: daily("temperature_2m_max"),
        low: daily("temperature_2m_min"),
        rain: daily("precipitation_probability_max").map(|r| r.clamp(0, 100)),
        summary: code.map(clock::readout::weather_code).unwrap_or_default(),
        warning: None,
    };
    (wx.temp.is_some() || wx.high.is_some()).then_some(wx)
}

fn from_open_meteo(phone: &dyn Phone, clock: &Clock) -> Option<Weather> {
    let url = open_meteo_url(clock)?;
    let body = phone.fetch(&url).ok()?;
    parse_open_meteo(
        &String::from_utf8_lossy(&body),
        &clock.settings.text("weather_place"),
    )
}

fn to_json(wx: &Weather, at: i64) -> String {
    json!({"at": at, "place": wx.place, "temp": wx.temp, "high": wx.high, "low": wx.low, "rain": wx.rain,
        "summary": wx.summary, "warning": wx.warning})
    .to_string()
}

fn from_json(text: &str) -> Option<(Weather, i64)> {
    let v: Value = serde_json::from_str(text).ok()?;
    let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let n = |k: &str| v.get(k).and_then(Value::as_i64);
    Some((
        Weather {
            place: s("place"),
            temp: n("temp"),
            high: n("high"),
            low: n("low"),
            rain: n("rain"),
            summary: s("summary"),
            warning: v.get("warning").and_then(Value::as_str).map(str::to_string),
        },
        n("at")?,
    ))
}

/// Fetches today's weather and keeps it (the job 20 minutes before a wake-up alarm).
pub fn fetch_weather(phone: &dyn Phone, clock: &Clock) -> Option<Weather> {
    let wx = from_plenty_weather(phone).or_else(|| from_open_meteo(phone, clock))?;
    let _ = phone.device_write(WEATHER_FILE, to_json(&wx, phone.now()).as_bytes());
    Some(wx)
}

/// Today's weather: as fetched in the last two hours, else fetched now.
pub fn weather(phone: &dyn Phone, clock: &Clock) -> Option<Weather> {
    let kept = phone
        .device_read(WEATHER_FILE)
        .and_then(|b| String::from_utf8(b).ok())
        .and_then(|t| from_json(&t));
    if let Some((wx, at)) = kept {
        if phone.now() - at < WEATHER_KEEP_MS {
            return Some(wx);
        }
    }
    fetch_weather(phone, clock)
}

/// Places by name for "Weather for" (Open-Meteo's search): (the place in words, latitude, longitude). The problem in
/// plain words when it can't look.
pub fn find_places(
    fetch: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    name: &str,
) -> Result<Vec<(String, String, String)>, String> {
    let q: String = name
        .trim()
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b == b'-' || b == b'.' {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect();
    let url = format!(
        "https://geocoding-api.open-meteo.com/v1/search?count=8&language=en&format=json&name={q}"
    );
    let body = fetch(&url).map_err(|_| crate::w("clk_weather_offline"))?;
    Ok(parse_places(&String::from_utf8_lossy(&body)))
}

/// Open-Meteo's search answer as places.
pub fn parse_places(text: &str) -> Vec<(String, String, String)> {
    let v: Value = serde_json::from_str(text).unwrap_or(Value::Null);
    v.get("results")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|o| {
                    let lat = o.get("latitude").and_then(Value::as_f64)?;
                    let lon = o.get("longitude").and_then(Value::as_f64)?;
                    let mut parts: Vec<String> = Vec::new();
                    for k in ["name", "admin1", "country"] {
                        let p = o.get(k).and_then(Value::as_str).unwrap_or("").trim();
                        if !p.is_empty() && !parts.iter().any(|x| x == p) {
                            parts.push(p.chars().take(60).collect());
                        }
                    }
                    Some((parts.join(", "), format!("{lat}"), format!("{lon}")))
                })
                .take(8)
                .collect()
        })
        .unwrap_or_default()
}

/// Today's events from the phone's calendars (None without calendar access).
pub fn events(phone: &dyn Phone) -> Option<Vec<Event>> {
    if !phone.calendar_allowed() {
        return None;
    }
    let tz = tz(phone);
    let now = Timestamp::from_millisecond(phone.now())
        .ok()?
        .to_zoned(tz.clone());
    let start = now.start_of_day().ok()?;
    let today = start.date();
    let from = start.timestamp().as_millisecond();
    let to = from + 86_400_000;
    let mut list: Vec<Event> = phone
        .events(from - 86_400_000, to + 86_400_000)
        .into_iter()
        .filter_map(|e| {
            let at = Timestamp::from_millisecond(e.begin).ok()?;
            let (day, h, m) = if e.all_day {
                (at.to_zoned(jiff::tz::TimeZone::UTC).date(), 0, 0)
            } else {
                let z = at.to_zoned(tz.clone());
                (z.date(), z.hour(), z.minute())
            };
            (day == today).then_some((
                e.begin,
                Event {
                    title: e.title,
                    at: (h, m),
                    all_day: e.all_day,
                },
            ))
        })
        .collect::<Vec<_>>()
        .into_iter()
        .map(|(_, e)| e)
        .collect();
    list.truncate(50);
    Some(list)
}

/// Plenty To Do's to-dos due today or overdue (None if it doesn't share).
pub fn todos(phone: &dyn Phone) -> Option<Vec<Todo>> {
    let rows = shared(phone, TODO_TODAY)?;
    let tz = tz(phone);
    let today = Timestamp::from_millisecond(phone.now())
        .ok()?
        .to_zoned(tz.clone())
        .date();
    Some(
        rows.iter()
            .take(50)
            .filter_map(|r| {
                let title = col(r, "title")?.trim().to_string();
                let due = col(r, "due")
                    .and_then(|s| s.parse::<i64>().ok())
                    .unwrap_or(0);
                let timed = col(r, "has_time") == Some("1");
                let at = Timestamp::from_millisecond(due)
                    .ok()
                    .map(|t| t.to_zoned(tz.clone()))
                    .filter(|z| timed && due > 0 && z.date() == today)
                    .map(|z| (z.hour(), z.minute()));
                Some(Todo { title, at })
            })
            .collect(),
    )
}

/// Everything the read-out is made from, now.
pub fn morning(phone: &dyn Phone, clock: &Clock) -> Morning {
    let s = &clock.settings;
    let tz = tz(phone);
    let now = Timestamp::from_millisecond(phone.now())
        .unwrap_or(Timestamp::UNIX_EPOCH)
        .to_zoned(tz.clone());
    let rings = crate::plan::rings(phone, clock);
    let next_alarm = rings
        .iter()
        .filter(|r| r.at > phone.now() + 60_000 && crate::timers::timer_of(&r.id).is_none())
        .filter(|r| !r.id.contains('#'))
        .min_by_key(|r| r.at)
        .and_then(|r| {
            let at = Timestamp::from_millisecond(r.at).ok()?.to_zoned(tz.clone());
            let label = clock
                .alarm(&r.id)
                .map(|a| a.label.clone())
                .unwrap_or_default();
            Some(NextAlarm {
                at: at.datetime(),
                label,
            })
        });
    Morning {
        now: now.datetime(),
        name: s.text("readout_name"),
        h24: clock.state.h24,
        weather: if s.bool("readout_weather") {
            weather(phone, clock)
        } else {
            None
        },
        events: if s.bool("readout_events") {
            events(phone)
        } else {
            None
        },
        todos: if s.bool("readout_todos") {
            todos(phone)
        } else {
            None
        },
        next_alarm,
    }
}

/// Reads it aloud (`sample`: only "This is how your morning read-out will sound").
pub fn start(phone: &dyn Phone, clock: &Clock, sample: bool) {
    let lines = if sample {
        vec![crate::w("clk_readout_sample")]
    } else {
        clock::readout::lines(&morning(phone, clock), &clock.settings)
    };
    let speed = clock.settings.int("readout_speed").clamp(50, 200) as f32 / 100.0;
    phone.speak(&lines, &clock.settings.text("readout_voice"), speed);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::{Fake, MONDAY_8AM};
    use crate::phone::CalEvent;

    #[test]
    fn plenty_weathers_today_comes_first() {
        let phone = Fake::new();
        let c = Clock::empty(&phone);
        phone.shared.borrow_mut().insert(
            WEATHER_TODAY.into(),
            vec![vec![
                ("place".into(), "Canberra".into()),
                ("temp".into(), "27.6".into()),
                ("high".into(), "31".into()),
                ("low".into(), "22".into()),
                ("rain".into(), "40".into()),
                ("summary".into(), "Partly cloudy".into()),
                ("updated".into(), (MONDAY_8AM - 3_600_000).to_string()),
            ]],
        );
        let wx = weather(&phone, &c).unwrap();
        assert_eq!(wx.temp, Some(28));
        assert_eq!(wx.place, "Canberra");
        assert!(phone.fetched.borrow().is_empty(), "no internet needed");
        // kept for two hours
        phone.shared.borrow_mut().clear();
        phone.now.set(MONDAY_8AM + 3_600_000);
        assert_eq!(weather(&phone, &c).unwrap().high, Some(31));
    }

    #[test]
    fn open_meteo_only_once_a_place_is_chosen_and_https() {
        let phone = Fake::new();
        let mut c = Clock::empty(&phone);
        assert!(weather(&phone, &c).is_none());
        assert!(
            phone.fetched.borrow().is_empty(),
            "nothing fetched without a place"
        );
        c.settings
            .set("weather_lat", &serde_json::json!("-35.23"))
            .unwrap();
        c.settings
            .set("weather_lon", &serde_json::json!("149.22"))
            .unwrap();
        c.settings
            .set(
                "weather_place",
                &serde_json::json!("Canberra, Australian Capital Territory"),
            )
            .unwrap();
        phone.web.borrow_mut().insert(
            "https://api.open-meteo.com/".into(),
            r#"{"current":{"temperature_2m":26.4,"weather_code":2},"daily":{"temperature_2m_max":[31.2],"temperature_2m_min":[22.0],"precipitation_probability_max":[5]}}"#.into(),
        );
        let wx = weather(&phone, &c).unwrap();
        assert_eq!(wx.place, "Canberra");
        assert_eq!(wx.temp, Some(26));
        assert!(!wx.summary.is_empty());
        assert!(phone.fetched.borrow()[0].starts_with("https://"));
    }

    #[test]
    fn places_are_found_by_name() {
        let phone = Fake::new();
        phone.web.borrow_mut().insert(
            "https://geocoding-api.open-meteo.com/".into(),
            r#"{"results":[{"name":"Canberra","admin1":"Australian Capital Territory","country":"Australia","latitude":-35.23,"longitude":149.22}]}"#.into(),
        );
        let p = find_places(&|u| phone.fetch(u), "Canb erra").unwrap();
        assert_eq!(p[0].0, "Canberra, Australian Capital Territory, Australia");
        assert!(phone.fetched.borrow()[0].ends_with("name=Canb%20erra"));
        let phone = Fake::new();
        assert!(find_places(&|u| phone.fetch(u), "x").is_err());
    }

    #[test]
    fn the_read_out_has_todays_events_and_to_dos() {
        let phone = Fake::new();
        let mut c = Clock::empty(&phone);
        c.settings
            .set("readout_weather", &serde_json::json!(false))
            .unwrap();
        *phone.calendar.borrow_mut() = Some(vec![CalEvent {
            id: 1,
            title: "Dentist".into(),
            begin: MONDAY_8AM + 3_600_000,
            end: MONDAY_8AM + 7_200_000,
            all_day: false,
        }]);
        phone.shared.borrow_mut().insert(
            TODO_TODAY.into(),
            vec![vec![("title".into(), "Call the bank".into())]],
        );
        start(&phone, &c, false);
        let said = phone.spoken.borrow().join(" ");
        assert!(said.starts_with("Good morning."), "{said}");
        assert!(said.contains("at 9 a.m., Dentist"), "{said}");
        assert!(said.contains("Call the bank"), "{said}");
        assert!(said.ends_with("Have a great day."));
    }
}
