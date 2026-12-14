//! "What this app sends" (the handover's §6.1): four switches, each for some record kinds. Off means that kind is
//! neither sent nor taken from the server. Plenty Connect, phone-to-phone and folder sync all go through
//! [`Sends::allows`] / [`Sends::filter`], so they follow the same switches.

use crate::record::{Kind, Record};
use crate::words::w;

/// The Plenty Connect collection Clock's records are in (0.20.4's `ClockSync.ALARMS`).
pub const COLLECTION: &str = "alarms";
/// The name of Clock's pull state on Plenty Connect (0.20.4's `ConnectPull(…, "clock")`).
pub const PULL_NAME: &str = "clock";
/// The phone-to-phone record that carries the settings (0.20.4's `ClockPhoneSync`).
pub const PHONE_SETTINGS_ID: &str = "settings";

/// One of the four switches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SendKind {
    /// Alarms and groups: `alarm`, `group`.
    AlarmsAndGroups,
    /// Timers, saved timers and saved times: `timer`, `laps`.
    Timers,
    /// World clocks: `city`.
    WorldClocks,
    /// Clock's settings: `settings`.
    Settings,
}

impl SendKind {
    /// The four, in the page's order.
    pub const ALL: [SendKind; 4] = [
        SendKind::AlarmsAndGroups,
        SendKind::Timers,
        SendKind::WorldClocks,
        SendKind::Settings,
    ];

    /// The record kinds it covers.
    pub fn kinds(self) -> &'static [Kind] {
        match self {
            SendKind::AlarmsAndGroups => &[Kind::Alarm, Kind::Group],
            SendKind::Timers => &[Kind::Timer, Kind::Laps],
            SendKind::WorldClocks => &[Kind::City],
            SendKind::Settings => &[Kind::Settings],
        }
    }

    /// The switch a record kind comes under.
    pub fn of(kind: Kind) -> SendKind {
        match kind {
            Kind::Alarm | Kind::Group => SendKind::AlarmsAndGroups,
            Kind::Timer | Kind::Laps => SendKind::Timers,
            Kind::City => SendKind::WorldClocks,
            Kind::Settings => SendKind::Settings,
        }
    }

    /// Its key, for keeping the switch.
    pub fn key(self) -> &'static str {
        match self {
            SendKind::AlarmsAndGroups => "alarms",
            SendKind::Timers => "timers",
            SendKind::WorldClocks => "cities",
            SendKind::Settings => "settings",
        }
    }

    /// Its words on the page.
    pub fn words(self) -> String {
        w(match self {
            SendKind::AlarmsAndGroups => "clk_sends_alarms",
            SendKind::Timers => "clk_sends_timers",
            SendKind::WorldClocks => "clk_sends_cities",
            SendKind::Settings => "clk_sends_settings",
        })
    }
}

/// The four switches. All on by default (and on takeover).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sends {
    /// Alarms and groups.
    pub alarms: bool,
    /// Timers, saved timers and saved times.
    pub timers: bool,
    /// World clocks.
    pub cities: bool,
    /// Clock's settings.
    pub settings: bool,
}

impl Default for Sends {
    fn default() -> Self {
        Sends {
            alarms: true,
            timers: true,
            cities: true,
            settings: true,
        }
    }
}

impl Sends {
    /// Whether a switch is on.
    pub fn is_on(&self, k: SendKind) -> bool {
        match k {
            SendKind::AlarmsAndGroups => self.alarms,
            SendKind::Timers => self.timers,
            SendKind::WorldClocks => self.cities,
            SendKind::Settings => self.settings,
        }
    }

    /// Turns a switch on or off.
    pub fn set(&mut self, k: SendKind, on: bool) {
        match k {
            SendKind::AlarmsAndGroups => self.alarms = on,
            SendKind::Timers => self.timers = on,
            SendKind::WorldClocks => self.cities = on,
            SendKind::Settings => self.settings = on,
        }
    }

    /// Whether a record of this kind may be sent or taken.
    pub fn allows(&self, kind: Kind) -> bool {
        self.is_on(SendKind::of(kind))
    }

    /// Whether data from elsewhere (its `kind` field) may be taken. Unknown kinds aren't.
    pub fn allows_data(&self, data: &serde_json::Value) -> bool {
        data.get("kind")
            .and_then(serde_json::Value::as_str)
            .and_then(Kind::parse)
            .is_some_and(|k| self.allows(k))
    }

    /// The records that may go (or come): every sync path uses this.
    pub fn filter<'a>(&self, records: &'a [Record]) -> Vec<&'a Record> {
        records.iter().filter(|r| self.allows(r.kind())).collect()
    }

    /// Nothing at all goes.
    pub fn none(&self) -> bool {
        SendKind::ALL.iter().all(|k| !self.is_on(*k))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::{Alarm, City, Item, SettingsRecord, TimerPreset};
    use serde_json::{json, Map};

    fn records() -> Vec<Record> {
        vec![
            Record::new("a", Item::Alarm(Alarm::new(0))),
            Record::new("t", Item::Timer(TimerPreset::new(60, "", 0))),
            Record::new(
                "c",
                Item::City(City {
                    zone: "Europe/London".into(),
                    name: "London".into(),
                    order: 0,
                    extra: Map::new(),
                }),
            ),
            Record::new(
                "s",
                Item::Settings(SettingsRecord {
                    values: Map::new(),
                    changed: 0,
                    extra: Map::new(),
                }),
            ),
        ]
    }

    #[test]
    fn every_kind_has_one_switch() {
        for k in Kind::ALL {
            let owners: Vec<SendKind> = SendKind::ALL
                .into_iter()
                .filter(|s| s.kinds().contains(&k))
                .collect();
            assert_eq!(owners, vec![SendKind::of(k)]);
        }
        assert_eq!(
            SendKind::ALL.map(SendKind::words),
            [
                "Alarms and groups",
                "Timers, saved timers and saved times",
                "World clocks",
                "Clock's settings"
            ]
        );
    }

    #[test]
    fn switches_filter_what_goes() {
        let all = records();
        let mut s = Sends::default();
        assert_eq!(s.filter(&all).len(), 4);
        s.set(SendKind::Timers, false);
        let ids: Vec<&str> = s.filter(&all).iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, ["a", "c", "s"]);
        assert!(!s.allows(Kind::Laps));
        assert!(s.allows(Kind::Group));
        assert!(!s.allows_data(&json!({"kind": "timer"})));
        assert!(s.allows_data(&json!({"kind": "alarm"})));
        assert!(!s.allows_data(&json!({"kind": "rocket"})));
        assert!(!s.allows_data(&json!(null)));
        for k in SendKind::ALL {
            s.set(k, false);
        }
        assert!(s.none());
        assert!(s.filter(&all).is_empty());
        assert_eq!(
            SendKind::ALL.map(SendKind::key),
            ["alarms", "timers", "cities", "settings"]
        );
    }
}
