//! Home Assistant (the handover's §8.9, 0.20.4's `HomeAssistant`): through Plenty Connect (the server holds Home
//! Assistant's address and token; only the entities an admin ticked) or straight to Home Assistant (an address on
//! this phone, plain http only on your own network, and a long-lived token sealed by the Keystore, never in a file
//! or sent anywhere else).
//!
//! What Clock does with it, never waiting on it (an alarm rings whatever happens):
//! - **A scene as it rings:** an alarm's own scene, light, script or switch, as a background job when it rings.
//! - **Wake-up lights:** chosen lights fade up (scenes and scripts run) `ha_lead` minutes before, from a quiet wake-up.
//! - **Events:** `plenty_clock_alarm` with `rang`, `snoozed` or `stopped`, for your own automations.

use plenty_sync::http::{Body, Http, Request};
use plenty_sync::Client;
use serde_json::{json, Value};

use clock::record::{ok_entity, Alarm, WAKE};
use clock::settings::Settings;

/// The event Clock sends.
pub const EVENT: &str = "plenty_clock_alarm";
/// What wake-up lights and scenes can be.
pub const DOMAINS: [&str; 4] = ["light", "scene", "script", "switch"];
/// The background jobs' start: `ha:scene:<id>`, `ha:lights:<id>`, `ha:event:<what>:<id>`.
pub const JOB: &str = "ha:";
/// The most an answer from Home Assistant may be (a big house's list of everything).
pub const MAX_ANSWER: usize = 4 * 1024 * 1024;

/// How Clock reaches Home Assistant (`ha`): `off`, `server` (through Plenty Connect) or `direct`.
pub fn mode(s: &Settings) -> String {
    s.text("ha")
}

/// Whether anything Home Assistant does is set up enough to try (the job finds out the rest).
pub fn on(s: &Settings) -> bool {
    match mode(s).as_str() {
        "server" => true,
        "direct" => !s.text("ha_address").trim().is_empty(),
        _ => false,
    }
}

/// The wake-up lights chosen (up to 20).
pub fn lights(s: &Settings) -> Vec<String> {
    s.text("ha_lights")
        .split(',')
        .map(str::trim)
        .filter(|e| e.contains('.') && ok_entity(e))
        .filter(|e| DOMAINS.iter().any(|d| e.split('.').next() == Some(d)))
        .take(20)
        .map(str::to_string)
        .collect()
}

/// The way in, for one job.
pub enum Way<'a> {
    /// Through Plenty Connect.
    Server(&'a Client),
    /// Straight to Home Assistant.
    Direct {
        /// Its address (`http://192.168.1.5:8123`).
        base: String,
        /// The long-lived access token.
        token: String,
        /// The network.
        http: &'a (dyn Http + 'static),
        /// Name lookups (plain http only to your own network).
        resolve: &'a (dyn Fn(&str) -> Option<Vec<std::net::IpAddr>> + Send + Sync + 'static),
    },
}

fn server_problem(e: &plenty_sync::SyncError) -> String {
    let key = match (e.status, e.code.as_str()) {
        (404, _) => "clk_ha_server_old",
        (_, "ha-off") => "clk_ha_off",
        (_, "ha-access") => "clk_ha_no_access",
        (_, "not-allowed") => "clk_ha_not_allowed",
        (429, _) | (_, "slow") => "clk_ha_slow",
        (0, _) => "clk_ha_server_unreachable",
        _ => return e.message.clone(),
    };
    crate::w(key)
}

impl Way<'_> {
    fn call(
        &self,
        method: &str,
        server_path: &str,
        direct_path: &str,
        body: Option<&Value>,
    ) -> Result<Value, String> {
        match self {
            Way::Server(c) => {
                if !c.is_joined() {
                    return Err(crate::w("clk_ha_no_server"));
                }
                c.call(method, server_path, body)
                    .map_err(|e| server_problem(&e))
            }
            Way::Direct {
                base,
                token,
                http,
                resolve,
            } => {
                let base = base.trim().trim_end_matches('/');
                if token.trim().is_empty() {
                    return Err(crate::w("clk_ha_no_token"));
                }
                if !base.starts_with("http://") && !base.starts_with("https://") {
                    return Err(crate::w("clk_ha_bad_address"));
                }
                let url = format!("{base}{direct_path}");
                // plain http only to your own network: the token would otherwise cross the internet unencrypted
                if !plenty_sync::net::safe_to_connect(&url, *resolve) {
                    return Err(crate::w("clk_ha_not_local"));
                }
                let bytes = body.map(|b| b.to_string().into_bytes()).unwrap_or_default();
                let r = http
                    .send(
                        Request {
                            method,
                            url,
                            headers: vec![
                                ("Authorization", format!("Bearer {}", token.trim())),
                                ("Content-Type", "application/json".into()),
                            ],
                            body: Body::Bytes(&bytes),
                            connect_timeout: std::time::Duration::from_secs(10),
                        },
                        None,
                    )
                    .map_err(|_| crate::w("clk_ha_unreachable"))?;
                if r.status == 401 {
                    return Err(crate::w("clk_ha_token_refused"));
                }
                if !(200..300).contains(&r.status) {
                    return Err(crate::fill("clk_ha_answered", &[&r.status.to_string()]));
                }
                if r.body.len() > MAX_ANSWER {
                    return Err(crate::w("clk_ha_failed"));
                }
                Ok(serde_json::from_slice(&r.body).unwrap_or(Value::Null))
            }
        }
    }

    /// The lights, scenes, scripts and switches that can be used: (entity, name), by kind then name.
    pub fn entities(&self) -> Result<Vec<(String, String)>, String> {
        let v = self.call(
            "GET",
            &format!("/api/v1/ha/entities?domains={}", DOMAINS.join(",")),
            "/api/states",
            None,
        )?;
        let mut out: Vec<(String, String)> = Vec::new();
        match self {
            Way::Server(_) => {
                for e in v
                    .get("entities")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                {
                    let Some(id) = e
                        .get("entity")
                        .and_then(Value::as_str)
                        .filter(|i| !i.is_empty() && ok_entity(i))
                    else {
                        continue;
                    };
                    let name = e.get("name").and_then(Value::as_str).unwrap_or(id);
                    out.push((
                        id.to_string(),
                        name.chars().take(clock::record::MAX_LABEL).collect(),
                    ));
                }
            }
            Way::Direct { .. } => {
                for e in v.as_array().into_iter().flatten() {
                    let Some(id) = e.get("entity_id").and_then(Value::as_str) else {
                        continue;
                    };
                    let domain = id.split('.').next().unwrap_or("");
                    if !DOMAINS.contains(&domain) || !ok_entity(id) {
                        continue;
                    }
                    let name = e
                        .get("attributes")
                        .and_then(|a| a.get("friendly_name"))
                        .and_then(Value::as_str)
                        .filter(|n| !n.trim().is_empty())
                        .unwrap_or(id);
                    out.push((
                        id.to_string(),
                        name.chars().take(clock::record::MAX_LABEL).collect(),
                    ));
                }
            }
        }
        let rank = |e: &str| {
            DOMAINS
                .iter()
                .position(|d| e.split('.').next() == Some(d))
                .unwrap_or(9)
        };
        out.sort_by(|a, b| {
            rank(&a.0)
                .cmp(&rank(&b.0))
                .then(a.1.to_lowercase().cmp(&b.1.to_lowercase()))
        });
        Ok(out)
    }

    /// Checks the connection: None when it works, or what's wrong in plain words. Through Plenty Connect it also
    /// says when nothing has been ticked yet, as that's what an admin needs to do next.
    pub fn test(&self) -> Option<String> {
        match self.entities() {
            Ok(found) if found.is_empty() && matches!(self, Way::Server(_)) => {
                Some(crate::w("clk_ha_none_ticked"))
            }
            Ok(_) => None,
            Err(e) => Some(e),
        }
    }

    /// Turns something on.
    pub fn turn_on(&self, entity: &str, brightness_fade: Option<i64>) -> Result<(), String> {
        let domain = entity.split('.').next().unwrap_or("");
        if !DOMAINS.contains(&domain) || !ok_entity(entity) {
            return Ok(());
        }
        let data = if domain == "light" {
            json!({"entity_id": entity, "brightness_pct": 100, "transition": brightness_fade.unwrap_or(2)})
        } else {
            json!({"entity_id": entity})
        };
        let server = json!({"domain": domain, "service": "turn_on", "data": data});
        self.call(
            "POST",
            "/api/v1/ha/service",
            &format!("/api/services/{domain}/turn_on"),
            Some(match self {
                Way::Server(_) => &server,
                Way::Direct { .. } => &data,
            }),
        )
        .map(|_| ())
    }

    /// Sends an event.
    pub fn event(&self, data: &Value) -> Result<(), String> {
        let server = json!({"type": EVENT, "data": data});
        self.call(
            "POST",
            "/api/v1/ha/event",
            &format!("/api/events/{EVENT}"),
            Some(match self {
                Way::Server(_) => &server,
                Way::Direct { .. } => data,
            }),
        )
        .map(|_| ())
    }
}

/// An alarm's event data (0.20.4's, with the phone's model).
pub fn event_data(what: &str, id: &str, a: &Alarm, device: &str) -> Value {
    json!({
        "event": what,
        "alarm_id": id,
        "label": a.label.chars().take(clock::record::MAX_LABEL).collect::<String>(),
        "time": format!("{:02}:{:02}", a.hour, a.minute),
        "wake_up": a.kind == WAKE,
        "device": device,
    })
}

/// The quiet wake-up for an alarm's wake-up lights, when they're on: `ha_lead` minutes before it rings.
pub fn lights_at(s: &Settings, a: &Alarm, ring: i64) -> Option<i64> {
    (on(s) && a.lights && !lights(s).is_empty())
        .then(|| ring - s.int("ha_lead").clamp(1, 120) * 60_000)
}

/// What to do as an alarm rings, snoozes or stops: the jobs to run (scene, event).
pub fn jobs_for(s: &Settings, what: &str, id: &str, a: &Alarm) -> Vec<String> {
    let mut out = Vec::new();
    if !on(s) {
        return out;
    }
    if what == "rang" && !a.scene.is_empty() && ok_entity(&a.scene) {
        out.push(format!("{JOB}scene:{id}"));
    }
    if s.bool("ha_events") {
        out.push(format!("{JOB}event:{what}:{id}"));
    }
    out
}

/// Runs one of the jobs (`ha:scene:<id>`, `ha:lights:<id>`, `ha:event:<what>:<id>`). A problem is let go.
pub fn run(
    job: &str,
    s: &Settings,
    alarm: Option<&Alarm>,
    way: &Way<'_>,
    device: &str,
) -> Result<(), String> {
    let rest = job.strip_prefix(JOB).unwrap_or(job);
    let Some(a) = alarm else { return Ok(()) };
    if let Some(_id) = rest.strip_prefix("scene:") {
        return way.turn_on(&a.scene, None);
    }
    if rest.starts_with("lights:") {
        let fade = s.int("ha_lead").clamp(1, 120) * 60;
        for e in lights(s) {
            let _ = way.turn_on(&e, Some(fade));
        }
        return Ok(());
    }
    if let Some(ev) = rest.strip_prefix("event:") {
        let (what, id) = ev.split_once(':').unwrap_or((ev, ""));
        return way.event(&event_data(what, id, a, device));
    }
    Ok(())
}

/// The alarm id a job is for.
pub fn job_alarm(job: &str) -> Option<&str> {
    let rest = job.strip_prefix(JOB)?;
    let (kind, rest) = rest.split_once(':')?;
    match kind {
        "event" => rest.split_once(':').map(|(_, id)| id),
        _ => Some(rest),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use plenty_sync::http::{NetError, Response};
    use std::sync::Mutex;

    struct FakeHa(Mutex<Vec<(String, String, String)>>, u16, String);

    impl Http for FakeHa {
        fn send(
            &self,
            r: Request<'_>,
            _sink: Option<&mut dyn std::io::Write>,
        ) -> Result<Response, NetError> {
            let body = match r.body {
                Body::Bytes(b) => String::from_utf8_lossy(b).to_string(),
                Body::Stream(..) => String::new(),
            };
            let auth = r
                .headers
                .iter()
                .find(|h| h.0 == "Authorization")
                .map(|h| h.1.clone())
                .unwrap_or_default();
            self.0
                .lock()
                .unwrap()
                .push((format!("{} {}", r.method, r.url), body, auth));
            Ok(Response {
                status: self.1,
                body: self.2.clone().into_bytes(),
                ..Response::default()
            })
        }
    }

    fn local(_: &str) -> Option<Vec<std::net::IpAddr>> {
        Some(vec!["192.168.1.5".parse().unwrap()])
    }

    #[test]
    fn straight_to_home_assistant() {
        let states = r#"[{"entity_id":"light.bedroom","attributes":{"friendly_name":"Bedroom"}},{"entity_id":"scene.wake","attributes":{"friendly_name":"Wake up"}},{"entity_id":"sensor.temp","attributes":{}},{"entity_id":"light.Bad Name"}]"#;
        let http = FakeHa(Mutex::new(Vec::new()), 200, states.into());
        let way = Way::Direct {
            base: "http://ha.lan:8123/".into(),
            token: "tok".into(),
            http: &http,
            resolve: &local,
        };
        let found = way.entities().unwrap();
        assert_eq!(
            found,
            vec![
                ("scene.wake".into(), "Wake up".into()),
                ("light.bedroom".into(), "Bedroom".into())
            ]
        );
        assert!(way.test().is_none());
        way.turn_on("light.bedroom", Some(900)).unwrap();
        let mut a = Alarm::new(0);
        a.hour = 6;
        a.label = "Work".into();
        way.event(&event_data("rang", "a1", &a, "Pixel 9a"))
            .unwrap();
        let sent = http.0.lock().unwrap().clone();
        assert_eq!(
            sent[1].0,
            "POST http://ha.lan:8123/api/services/light/turn_on"
        );
        assert!(sent[1].1.contains("\"transition\":900"));
        assert_eq!(sent[1].2, "Bearer tok");
        assert_eq!(
            sent[2].0,
            "POST http://ha.lan:8123/api/events/plenty_clock_alarm"
        );
        assert!(sent[2].1.contains("\"event\":\"rang\""));
        assert!(sent[2].1.contains("\"time\":\"06:00\""));
    }

    #[test]
    fn plain_http_only_at_home_and_plain_words() {
        let http = FakeHa(Mutex::new(Vec::new()), 401, String::new());
        let away = |_: &str| Some(vec!["8.8.8.8".parse().unwrap()]);
        let way = Way::Direct {
            base: "http://ha.example.com".into(),
            token: "t".into(),
            http: &http,
            resolve: &away,
        };
        assert_eq!(way.test(), Some(crate::w("clk_ha_not_local")));
        assert!(http.0.lock().unwrap().is_empty());
        let way = Way::Direct {
            base: "https://ha.example.com".into(),
            token: "t".into(),
            http: &http,
            resolve: &away,
        };
        assert_eq!(way.test(), Some(crate::w("clk_ha_token_refused")));
        let way = Way::Direct {
            base: "ha.lan".into(),
            token: "t".into(),
            http: &http,
            resolve: &local,
        };
        assert_eq!(way.test(), Some(crate::w("clk_ha_bad_address")));
        let way = Way::Direct {
            base: "http://1.2.3.4".into(),
            token: " ".into(),
            http: &http,
            resolve: &local,
        };
        assert_eq!(way.test(), Some(crate::w("clk_ha_no_token")));
    }

    #[test]
    fn what_happens_when() {
        let mut s = Settings::new();
        let mut a = Alarm::new(0);
        a.scene = "scene.wake".into();
        a.lights = true;
        assert!(jobs_for(&s, "rang", "a1", &a).is_empty());
        s.set("ha", &json!("server")).unwrap();
        assert_eq!(
            jobs_for(&s, "rang", "a1", &a),
            vec!["ha:scene:a1", "ha:event:rang:a1"]
        );
        assert_eq!(
            jobs_for(&s, "snoozed", "a1", &a),
            vec!["ha:event:snoozed:a1"]
        );
        assert_eq!(lights_at(&s, &a, 10_000_000), None);
        s.set("ha_lights", &json!("light.bed,scene.morning"))
            .unwrap();
        assert_eq!(lights(&s), vec!["light.bed", "scene.morning"]);
        assert_eq!(
            lights_at(&s, &a, 10_000_000),
            Some(10_000_000 - 15 * 60_000)
        );
        assert_eq!(job_alarm("ha:event:rang:a1"), Some("a1"));
        assert_eq!(job_alarm("ha:lights:a2"), Some("a2"));
        s.set("ha", &json!("direct")).unwrap();
        assert!(!on(&s));
    }
}
