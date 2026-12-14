//! The morning read-out's words (0.20.4's `Readout.words` and `Quotes`): a friendly good morning, the time and
//! date, the weather, today's calendar and to-dos, your next alarm, and a thought for the day. The phone's shell
//! fetches the parts (the calendar, Plenty Weather or Open-Meteo, Plenty To Do) and reads the lines aloud.

use jiff::civil::{Date, DateTime};

use crate::format::{day_full, day_number, month_full};
use crate::settings::Settings;
use crate::words::{count, fill, w};

/// 0.20.4's thoughts for the day, exactly (one a day, the same all day).
pub const QUOTES: [&str; 40] = [
    "Well begun is half done. Aristotle.",
    "A journey of a thousand miles begins with a single step. Lao Tzu.",
    "Energy and persistence conquer all things. Benjamin Franklin.",
    "Little by little, one travels far. A Spanish proverb.",
    "Do what you can, with what you have, where you are. Theodore Roosevelt.",
    "Nothing will work unless you do. Maya Angelou.",
    "The best way out is always through. Robert Frost.",
    "Patience is bitter, but its fruit is sweet. Aristotle.",
    "Every day is a new beginning. A proverb.",
    "Fall seven times, stand up eight. A Japanese proverb.",
    "He who has a why to live can bear almost any how. Friedrich Nietzsche.",
    "The future depends on what you do today. Mahatma Gandhi.",
    "It does not matter how slowly you go, as long as you do not stop. Confucius.",
    "Be kind, for everyone you meet is fighting a hard battle. Ian Maclaren.",
    "Today is the first day of the rest of your life. A saying.",
    "Make each day your masterpiece. John Wooden.",
    "Happiness depends upon ourselves. Aristotle.",
    "Courage is grace under pressure. Ernest Hemingway.",
    "What we think, we become. A saying of the Buddha.",
    "Begin, and the work will be completed. Marcus Aurelius.",
    "Waste no more time arguing what a good person should be. Be one. Marcus Aurelius.",
    "Luck is what happens when preparation meets opportunity. Seneca.",
    "While we wait for life, life passes. Seneca.",
    "Great things are done by a series of small things brought together. Vincent van Gogh.",
    "Keep your face to the sunshine and you cannot see a shadow. Helen Keller.",
    "Alone we can do so little; together we can do so much. Helen Keller.",
    "Act as if what you do makes a difference. It does. William James.",
    "Write it on your heart that every day is the best day in the year. Ralph Waldo Emerson.",
    "Do not wait; the time will never be just right. Napoleon Hill.",
    "Well done is better than well said. Benjamin Franklin.",
    "Early to bed and early to rise makes a man healthy, wealthy and wise. Benjamin Franklin.",
    "The secret of getting ahead is getting started. A saying.",
    "Simplicity is the ultimate sophistication. A saying.",
    "No act of kindness, however small, is ever wasted. Aesop.",
    "Slow and steady wins the race. Aesop.",
    "Where there is a will, there is a way. A proverb.",
    "Many hands make light work. A proverb.",
    "The early bird catches the worm. A proverb.",
    "A smooth sea never made a skilled sailor. A proverb.",
    "Knowing is not enough; we must apply. Johann Wolfgang von Goethe.",
];

/// Days since 1 January 1970.
fn epoch_day(d: Date) -> i64 {
    let start = jiff::civil::date(1970, 1, 1);
    d.since((jiff::Unit::Day, start))
        .map(|s| i64::from(s.get_days()))
        .unwrap_or(0)
}

/// The thought for a day: a different one each day, the same all day.
pub fn quote(day: Date) -> &'static str {
    let n = QUOTES.len() as i64;
    QUOTES
        .get(epoch_day(day).rem_euclid(n) as usize)
        .copied()
        .unwrap_or_default()
}

/// "6 a.m.", "6:30 a.m.", or "18:30" in the 24-hour clock.
pub fn spoken_time(hour: i8, minute: i8, h24: bool) -> String {
    if h24 {
        return format!("{hour}:{minute:02}");
    }
    let h = if hour % 12 == 0 { 12 } else { hour % 12 };
    let ap = if hour < 12 { "a.m." } else { "p.m." };
    if minute == 0 {
        format!("{h} {ap}")
    } else {
        format!("{h}:{minute:02} {ap}")
    }
}

/// "1st", "2nd", "3rd", "11th", "22nd".
pub fn ordinal(n: i8) -> String {
    let suffix = if (11..=13).contains(&(n % 100)) {
        "th"
    } else {
        match n % 10 {
            1 => "st",
            2 => "nd",
            3 => "rd",
            _ => "th",
        }
    };
    format!("{n}{suffix}")
}

/// A WMO weather code (Open-Meteo's) in words: "clear", "partly cloudy", "raining"...
pub fn weather_code(code: i64) -> String {
    w(match code {
        0 => "clk_wx_clear",
        1 | 2 => "clk_wx_partly",
        3 => "clk_wx_cloudy",
        45 | 48 => "clk_wx_fog",
        51..=57 => "clk_wx_drizzle",
        61..=67 | 80..=82 => "clk_wx_rain",
        71..=77 | 85 | 86 => "clk_wx_snow",
        95..=99 => "clk_wx_storm",
        _ => "clk_wx_mixed",
    })
}

/// Today's weather, from Plenty Weather or Open-Meteo, in your units.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Weather {
    /// The place ("" for none).
    pub place: String,
    /// The temperature now.
    pub temp: Option<i64>,
    /// Today's top.
    pub high: Option<i64>,
    /// Today's low.
    pub low: Option<i64>,
    /// The chance of rain, percent.
    pub rain: Option<i64>,
    /// The weather in words ("Partly cloudy").
    pub summary: String,
    /// A weather warning (Plenty Weather's), if there is one.
    pub warning: Option<String>,
}

/// The weather as a sentence or two; `None` with no temperature at all.
pub fn weather_sentence(wx: &Weather) -> Option<String> {
    if wx.temp.is_none() && wx.high.is_none() {
        return None;
    }
    let summary = crate::json::take(wx.summary.trim(), 80).to_lowercase();
    let place = crate::json::take(wx.place.trim(), 80);
    let mut parts: Vec<String> = Vec::new();
    if let Some(t) = wx.temp {
        let s = if place.is_empty() {
            fill("clk_ro_weather_now", &[&t.to_string(), &summary])
        } else {
            fill("clk_ro_weather_now_in", &[&place, &t.to_string(), &summary])
        };
        // with no summary, "…degrees and ." becomes "…degrees."
        let s = s.trim().to_string();
        let s = match s.strip_suffix(" and .") {
            Some(head) => format!("{head}."),
            None => s,
        };
        parts.push(s);
    }
    if let Some(h) = wx.high {
        parts.push(fill(
            "clk_ro_weather_day",
            &[&h.to_string(), &wx.low.unwrap_or(h).to_string()],
        ));
    }
    if let Some(r) = wx.rain.map(|r| r.clamp(0, 100)) {
        parts.push(if r >= 10 {
            fill("clk_ro_rain", &[&r.to_string()])
        } else {
            w("clk_ro_no_rain")
        });
    }
    let sentence = parts.join(" ");
    match wx
        .warning
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(warn) => Some(format!(
            "{} {sentence}",
            fill("clk_ro_warning", &[&crate::json::take(warn, 200)])
        )),
        None => Some(sentence),
    }
}

/// One of today's calendar events.
#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    /// Its title ("" reads as "(No title)").
    pub title: String,
    /// When it starts today (hour, minute); ignored for an all-day one.
    pub at: (i8, i8),
    /// All day.
    pub all_day: bool,
}

/// A to-do due today or overdue.
#[derive(Debug, Clone, PartialEq)]
pub struct Todo {
    /// Its title.
    pub title: String,
    /// Its time, if it has one today.
    pub at: Option<(i8, i8)>,
}

/// The alarm that rings next.
#[derive(Debug, Clone, PartialEq)]
pub struct NextAlarm {
    /// When (local).
    pub at: DateTime,
    /// Its label.
    pub label: String,
}

/// What the read-out is made from.
#[derive(Debug, Clone, PartialEq)]
pub struct Morning {
    /// Now (local).
    pub now: DateTime,
    /// Your name: Settings' `readout_name`, else your Plenty Connect first name, else "".
    pub name: String,
    /// The 24-hour clock.
    pub h24: bool,
    /// Today's weather, if it could be found.
    pub weather: Option<Weather>,
    /// Today's events; `None` without calendar access.
    pub events: Option<Vec<Event>>,
    /// Today's to-dos; `None` if Plenty To Do doesn't share.
    pub todos: Option<Vec<Todo>>,
    /// The next alarm, if any (from a minute after now).
    pub next_alarm: Option<NextAlarm>,
}

fn join(list: &[String]) -> String {
    match list.split_last() {
        None => String::new(),
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{}; {} {last}", rest.join("; "), w("clk_ro_and")),
    }
}

/// The calendar's sentence: "You have 2 things on today: at 9:30 a.m., Dentist; and all day, Show day."
pub fn events_sentence(events: &[Event], h24: bool) -> String {
    if events.is_empty() {
        return w("clk_ro_no_events");
    }
    let list: Vec<String> = events
        .iter()
        .take(6)
        .map(|e| {
            let title = if e.title.trim().is_empty() {
                w("clk_no_title")
            } else {
                e.title.trim().to_string()
            };
            if e.all_day {
                fill("clk_ro_all_day", &[&title])
            } else {
                fill("clk_ro_at", &[&spoken_time(e.at.0, e.at.1, h24), &title])
            }
        })
        .collect();
    format!(
        "{} {}.",
        count("clk_ro_events", events.len() as i64),
        join(&list)
    )
}

/// The to-dos' sentence: "2 to-dos are due today: at 9 a.m., call the bank; and buy milk."
pub fn todos_sentence(todos: &[Todo], h24: bool) -> String {
    let titles: Vec<String> = todos
        .iter()
        .filter_map(|t| {
            let title = crate::json::take(t.title.trim(), 100);
            if title.is_empty() {
                return None;
            }
            Some(match t.at {
                Some((h, m)) => fill("clk_ro_at", &[&spoken_time(h, m, h24), &title]),
                None => title,
            })
        })
        .take(50)
        .collect();
    if titles.is_empty() {
        return w("clk_ro_no_todos");
    }
    let shown: Vec<String> = titles.iter().take(5).cloned().collect();
    format!(
        "{} {}.",
        count("clk_ro_todos", titles.len() as i64),
        join(&shown)
    )
}

/// The whole read-out, as sentences, with the parts Settings turn on.
pub fn lines(m: &Morning, settings: &Settings) -> Vec<String> {
    let mut out = Vec::new();
    let hello = match m.now.hour() {
        4..=11 => w("clk_ro_morning"),
        12..=16 => w("clk_ro_afternoon"),
        _ => w("clk_ro_evening"),
    };
    let name = m.name.trim();
    out.push(if name.is_empty() {
        format!("{hello}.")
    } else {
        format!("{hello}, {name}.")
    });
    let today = m.now.date();
    if settings.bool("readout_date") {
        out.push(fill(
            "clk_ro_date",
            &[
                &spoken_time(m.now.hour(), m.now.minute(), m.h24),
                day_full(day_number(today)),
                &ordinal(today.day()),
                month_full(today.month()),
            ],
        ));
    }
    if settings.bool("readout_weather") {
        if let Some(s) = m.weather.as_ref().and_then(weather_sentence) {
            out.push(s);
        }
    }
    if settings.bool("readout_events") {
        if let Some(e) = &m.events {
            out.push(events_sentence(e, m.h24));
        }
    }
    if settings.bool("readout_todos") {
        if let Some(t) = &m.todos {
            out.push(todos_sentence(t, m.h24));
        }
    }
    if settings.bool("readout_alarms") {
        if let Some(a) = &m.next_alarm {
            let day = a.at.date();
            let when = if day == today {
                w("clk_today").to_lowercase()
            } else if Some(day) == today.tomorrow().ok() {
                w("clk_tomorrow").to_lowercase()
            } else {
                day_full(day_number(day)).to_string()
            };
            let head = fill(
                "clk_ro_next_alarm",
                &[&when, &spoken_time(a.at.hour(), a.at.minute(), m.h24)],
            );
            out.push(if a.label.trim().is_empty() {
                // "…at 7:15 a.m." already ends the sentence (0.20.4 added a second full stop; spoken the same)
                if head.ends_with('.') {
                    head
                } else {
                    format!("{head}.")
                }
            } else {
                format!("{head}, {}.", a.label)
            });
        }
    }
    if settings.bool("readout_quote") {
        out.push(fill("clk_ro_quote", &[quote(today)]));
    }
    out.push(w("clk_ro_bye"));
    out
}

/// Whether an alarm has the read-out after it's stopped: its own choice, else on for wake-up alarms when it's on
/// in Settings.
pub fn wanted(alarm_readout: &str, is_wake: bool, settings_readout: bool) -> bool {
    match alarm_readout {
        "on" => true,
        "off" => false,
        _ => is_wake && settings_readout,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;
    use serde_json::json;

    fn morning() -> Morning {
        Morning {
            // Monday 14 December 2026, 6:30 am
            now: date(2026, 12, 14).at(6, 30, 0, 0),
            name: "Declan".into(),
            h24: false,
            weather: Some(Weather {
                place: "Townsville".into(),
                temp: Some(26),
                high: Some(31),
                low: Some(23),
                rain: Some(40),
                summary: "Partly cloudy".into(),
                warning: None,
            }),
            events: Some(vec![
                Event {
                    title: "Dentist".into(),
                    at: (9, 30),
                    all_day: false,
                },
                Event {
                    title: "Show day".into(),
                    at: (0, 0),
                    all_day: true,
                },
            ]),
            todos: Some(vec![
                Todo {
                    title: "Call the bank".into(),
                    at: Some((9, 0)),
                },
                Todo {
                    title: "Buy milk".into(),
                    at: None,
                },
            ]),
            next_alarm: Some(NextAlarm {
                at: date(2026, 12, 15).at(6, 0, 0, 0),
                label: "Work".into(),
            }),
        }
    }

    #[test]
    fn the_whole_read_out() {
        let mut s = Settings::new();
        s.set("readout_quote", &json!(true)).ok();
        assert_eq!(
            lines(&morning(), &s),
            vec![
                "Good morning, Declan.",
                "It's 6:30 a.m. on Monday, the 14th of December.",
                "In Townsville it's 26 degrees and partly cloudy. Today's top is 31, and the low is 23. There's a 40 percent chance of rain.",
                "You have 2 things on today: at 9:30 a.m., Dentist; and all day, Show day.",
                "2 to-dos are due today: at 9 a.m., Call the bank; and Buy milk.",
                "Your next alarm is tomorrow at 6 a.m., Work.",
                &format!("Here's a thought for the day. {}", quote(date(2026, 12, 14))),
                "Have a great day.",
            ]
        );
    }

    #[test]
    fn parts_turned_off_or_missing() {
        let mut s = Settings::new();
        for k in [
            "readout_date",
            "readout_weather",
            "readout_events",
            "readout_todos",
            "readout_alarms",
        ] {
            s.set(k, &json!(false)).ok();
        }
        let mut m = morning();
        m.name = " ".into();
        m.now = date(2026, 12, 14).at(13, 0, 0, 0);
        assert_eq!(lines(&m, &s), vec!["Good afternoon.", "Have a great day."]);
        let s = Settings::new();
        m.now = date(2026, 12, 14).at(20, 5, 0, 0);
        m.weather = None;
        m.events = None;
        m.todos = Some(vec![]);
        m.next_alarm = Some(NextAlarm {
            at: date(2026, 12, 14).at(21, 0, 0, 0),
            label: String::new(),
        });
        m.h24 = true;
        assert_eq!(
            lines(&m, &s),
            vec![
                "Good evening.",
                "It's 20:05 on Monday, the 14th of December.",
                "No to-dos due today.",
                "Your next alarm is today at 21:00.",
                "Have a great day.",
            ]
        );
        m.next_alarm = Some(NextAlarm {
            at: date(2026, 12, 17).at(7, 15, 0, 0),
            label: String::new(),
        });
        m.h24 = false;
        assert_eq!(
            lines(&m, &s).get(3).map(String::as_str),
            Some("Your next alarm is Thursday at 7:15 a.m.")
        );
        assert_eq!(
            events_sentence(&[], false),
            "Nothing in your calendar today."
        );
    }

    #[test]
    fn weather_sentences() {
        let wx = Weather {
            temp: Some(12),
            summary: String::new(),
            rain: Some(5),
            warning: Some("Severe thunderstorms".into()),
            ..Weather::default()
        };
        assert_eq!(
            weather_sentence(&wx).as_deref(),
            Some("Weather warning: Severe thunderstorms. It's 12 degrees. No rain expected.")
        );
        let only_high = Weather {
            high: Some(30),
            ..Weather::default()
        };
        assert_eq!(
            weather_sentence(&only_high).as_deref(),
            Some("Today's top is 30, and the low is 30.")
        );
        assert_eq!(weather_sentence(&Weather::default()), None);
        assert_eq!(weather_code(0), "clear");
        assert_eq!(weather_code(2), "partly cloudy");
        assert_eq!(weather_code(81), "raining");
        assert_eq!(weather_code(86), "snowing");
        assert_eq!(weather_code(96), "stormy");
        assert_eq!(weather_code(-1), "changeable");
    }

    #[test]
    fn one_event_and_lots_of_todos() {
        let one = [Event {
            title: " ".into(),
            at: (14, 0),
            all_day: false,
        }];
        assert_eq!(
            events_sentence(&one, false),
            "You have one thing on today: at 2 p.m., (No title)."
        );
        let many: Vec<Todo> = (1..=7)
            .map(|n| Todo {
                title: format!("T{n}"),
                at: None,
            })
            .collect();
        assert_eq!(
            todos_sentence(&many, false),
            "7 to-dos are due today: T1; T2; T3; T4; and T5."
        );
        let single = [Todo {
            title: "Bins".into(),
            at: None,
        }];
        assert_eq!(
            todos_sentence(&single, false),
            "One to-do is due today: Bins."
        );
    }

    #[test]
    fn small_pieces() {
        assert_eq!(
            [1, 2, 3, 4, 11, 12, 13, 21, 22, 31].map(ordinal),
            ["1st", "2nd", "3rd", "4th", "11th", "12th", "13th", "21st", "22nd", "31st"]
        );
        assert_eq!(spoken_time(0, 0, false), "12 a.m.");
        assert_eq!(spoken_time(12, 5, false), "12:05 p.m.");
        assert_eq!(spoken_time(7, 5, true), "7:05");
        // 2026-12-07 is day 20,794 since 1970: 20794 mod 40 = 34
        assert_eq!(
            quote(date(2026, 12, 7)),
            "Slow and steady wins the race. Aesop."
        );
        assert_eq!(
            quote(date(1970, 1, 1)),
            "Well begun is half done. Aristotle."
        );
        assert_eq!(
            quote(date(1969, 12, 31)),
            "Knowing is not enough; we must apply. Johann Wolfgang von Goethe."
        );
        assert!(QUOTES.iter().all(|q| q.split(' ').count() < 20));
        assert!(wanted("on", false, false));
        assert!(!wanted("off", true, true));
        assert!(wanted("default", true, true));
        assert!(!wanted("default", false, true));
    }
}
