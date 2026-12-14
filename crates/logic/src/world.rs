//! The World tab (handover §5.4): your own city with a small analogue clock, Compare times, your cities with how
//! far ahead or behind they are, adding one from the bundled list, moving, sharing and removing.

use clock::record::{City, Item};
use clock::world::{city_line, compare_offset, compare_words, zone, Place};
use jiff::{SignedDuration, Timestamp};

use crate::keep::{new_id, Clock};
use crate::phone::Phone;
use crate::plan::tz;

/// A time split for showing: "12:30" and "am" (nothing on a 24-hour clock).
pub fn split_time(text: &str) -> (String, String) {
    match text.rsplit_once(' ') {
        Some((t, h)) => (t.to_string(), h.to_string()),
        None => (text.to_string(), String::new()),
    }
}

/// Your own city's card.
#[derive(Debug, Clone, PartialEq)]
pub struct Home {
    /// "10:30".
    pub time: String,
    /// "am".
    pub half: String,
    /// "Tuesday 15 December".
    pub date: String,
    /// The city, from the phone's time zone.
    pub city: String,
    /// The hour hand, degrees from 12.
    pub hour_deg: f32,
    /// The minute hand.
    pub minute_deg: f32,
}

/// A city's card.
#[derive(Debug, Clone, PartialEq)]
pub struct CityCard {
    /// Its record's id.
    pub id: String,
    /// "London".
    pub name: String,
    /// "Today · 10 h behind".
    pub line: String,
    /// "12:30".
    pub time: String,
    /// "am".
    pub half: String,
}

/// "Tuesday 15 December".
pub fn long_date(d: jiff::civil::Date) -> String {
    format!(
        "{} {} {}",
        clock::format::day_full(clock::format::day_number(d)),
        d.day(),
        clock::format::month_full(d.month())
    )
}

/// Your own city's card at `now`.
pub fn home(phone: &dyn Phone, h24: bool) -> Home {
    let here = tz(phone);
    let z = Timestamp::from_millisecond(phone.now())
        .unwrap_or(Timestamp::UNIX_EPOCH)
        .to_zoned(here);
    let (time, half) = split_time(&clock::format::time_text(z.hour(), z.minute(), h24));
    let m = f32::from(z.minute()) + f32::from(z.second()) / 60.0;
    Home {
        time,
        half,
        date: long_date(z.date()),
        city: clock::world::city_name(&phone.zone()),
        hour_deg: (f32::from(z.hour() % 12) + m / 60.0) * 30.0,
        minute_deg: m * 6.0,
    }
}

/// Your cities at now plus `offset` minutes (Compare times).
pub fn cards(phone: &dyn Phone, clock: &Clock, offset: i32, h24: bool) -> Vec<CityCard> {
    let here = tz(phone);
    let now = Timestamp::from_millisecond(phone.now()).unwrap_or(Timestamp::UNIX_EPOCH);
    let at = now
        .checked_add(SignedDuration::from_mins(i64::from(offset)))
        .unwrap_or(now);
    clock
        .cities()
        .into_iter()
        .map(|(id, c)| {
            let there = zone(&c.zone).unwrap_or(jiff::tz::TimeZone::UTC);
            let (time, half) = split_time(&clock::world::time_in(&there, at, h24));
            CityCard {
                id: id.to_string(),
                name: if c.name.trim().is_empty() {
                    clock::world::city_name(&c.zone)
                } else {
                    c.name.clone()
                },
                line: city_line(&here, &there, at),
                time,
                half,
            }
        })
        .collect()
}

/// The Compare times card's words for a slider position (0 to 192, 96 now).
pub fn compare(phone: &dyn Phone, position: i32, h24: bool) -> (i32, String) {
    let off = compare_offset(position);
    let now = Timestamp::from_millisecond(phone.now()).unwrap_or(Timestamp::UNIX_EPOCH);
    (off, compare_words(off, &tz(phone), now, h24))
}

/// Adds a city at the end (one already there isn't added again). False when it was there.
pub fn add(phone: &dyn Phone, clock: &mut Clock, place: &Place) -> bool {
    if clock.cities().iter().any(|(_, c)| c.zone == place.zone) {
        return false;
    }
    let order = clock
        .cities()
        .iter()
        .map(|(_, c)| c.order + 1)
        .max()
        .unwrap_or(0);
    let id = new_id(clock.prefix.as_deref());
    clock.put_item(
        phone,
        &id,
        Item::City(City {
            zone: place.zone.clone(),
            name: place.name.clone(),
            order,
            extra: serde_json::Map::new(),
        }),
    );
    phone.widgets_changed(&crate::plan::tile_line(
        phone,
        clock,
        &crate::plan::rings(phone, clock),
    ));
    true
}

/// Moves a city one place up (-1) or down (1).
pub fn move_city(phone: &dyn Phone, clock: &mut Clock, id: &str, by: i64) {
    let mut list: Vec<(String, City)> = clock
        .cities()
        .into_iter()
        .map(|(i, c)| (i.to_string(), c.clone()))
        .collect();
    let Some(at) = list.iter().position(|(i, _)| i == id) else {
        return;
    };
    let to = at as i64 + by;
    if to < 0 || to >= list.len() as i64 {
        return;
    }
    let item = list.remove(at);
    list.insert(to as usize, item);
    for (n, (i, mut c)) in list.into_iter().enumerate() {
        if c.order != n as i64 {
            c.order = n as i64;
            clock.put_item(phone, &i, Item::City(c));
        }
    }
}

/// A city as words to share ("World clock: London (Europe/London)").
pub fn share_words(c: &City) -> String {
    crate::fill("clk_share_city_words", &[&c.name, &c.zone])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::Fake;

    #[test]
    fn cities_show_their_time_and_how_far_off() {
        let dir = tempfile::tempdir().unwrap();
        let phone = Fake::new();
        let mut c = Clock::open(&phone, Some(dir.path()));
        let london = clock::world::search("London")
            .into_iter()
            .find(|p| p.zone == "Europe/London")
            .unwrap();
        assert!(add(&phone, &mut c, &london));
        assert!(!add(&phone, &mut c, &london), "not twice");
        let tokyo = clock::world::search("Tokyo").remove(0);
        add(&phone, &mut c, &tokyo);
        let cards = cards(&phone, &c, 0, false);
        // Monday 8 am in Brisbane is Sunday 10 pm in London
        assert_eq!(cards[0].name, "London");
        assert_eq!(cards[0].time, "10:00");
        assert_eq!(cards[0].half, "pm");
        assert_eq!(cards[0].line, "Yesterday · 10 h behind");
        assert_eq!(cards[1].line, "Today · 1 h behind");
        // Compare times: 3 h from now
        let later = super::cards(&phone, &c, 180, false);
        assert_eq!(later[0].line, "Today · 10 h behind");
        assert_eq!(later[0].time, "1:00");
        let (off, words) = compare(&phone, 96 + 12, false);
        assert_eq!(off, 180);
        assert!(words.contains("11:00 am here"), "{words}");
        move_city(&phone, &mut c, &cards[1].id, -1);
        assert_eq!(c.cities()[0].1.name, "Tokyo");
        let h = home(&phone, false);
        assert_eq!(h.city, "Brisbane");
        assert_eq!((h.time.as_str(), h.half.as_str()), ("8:00", "am"));
        assert_eq!(h.date, "Monday 7 December");
        assert!((h.hour_deg - 240.0).abs() < 0.01);
    }
}
