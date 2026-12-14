//! Reading values the way 0.20.4's `org.json` `opt*` calls did: a number written as text still counts, a missing or
//! null value gives the default, and nothing ever fails.

use serde_json::{Map, Value};

/// A whole number: a JSON number (a fraction is cut short, as Java's cast did) or text holding one.
pub fn opt_i64(o: &Map<String, Value>, key: &str) -> Option<i64> {
    value_i64(o.get(key)?)
}

/// [`opt_i64`] for a value on its own (an array's element).
pub fn value_i64(v: &Value) -> Option<i64> {
    match v {
        Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(f64_to_i64)),
        Value::String(s) => {
            let t = s.trim();
            t.parse::<i64>()
                .ok()
                .or_else(|| t.parse::<f64>().ok().map(f64_to_i64))
        }
        _ => None,
    }
}

/// Java's `(long) d`: NaN is 0, and the ends saturate.
fn f64_to_i64(d: f64) -> i64 {
    if d.is_nan() {
        0
    } else {
        // `as` saturates for floats in Rust, as Java does
        d as i64
    }
}

/// A whole number that fits an `int`, as `optInt` read it (bigger ones are held at the ends).
pub fn opt_i32(o: &Map<String, Value>, key: &str) -> Option<i64> {
    opt_i64(o, key).map(|n| n.clamp(i64::from(i32::MIN), i64::from(i32::MAX)))
}

/// true or false: a JSON boolean, or the text "true" or "false" in any case.
pub fn opt_bool(o: &Map<String, Value>, key: &str) -> Option<bool> {
    match o.get(key)? {
        Value::Bool(b) => Some(*b),
        Value::String(s) if s.eq_ignore_ascii_case("true") => Some(true),
        Value::String(s) if s.eq_ignore_ascii_case("false") => Some(false),
        _ => None,
    }
}

/// Text: a JSON string, or a number or boolean as text. Null or missing is `None` (null clears a field).
pub fn opt_str(o: &Map<String, Value>, key: &str) -> Option<String> {
    match o.get(key)? {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// The first `max` characters of `s`.
pub fn take(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn opt_reads_like_org_json() {
        let v = json!({"a": 5, "b": "7", "c": 2.9, "d": "true", "e": null, "f": [1], "g": 1e300, "h": "x"});
        let o = v.as_object().cloned().unwrap_or_default();
        assert_eq!(opt_i64(&o, "a"), Some(5));
        assert_eq!(opt_i64(&o, "b"), Some(7));
        assert_eq!(opt_i64(&o, "c"), Some(2));
        assert_eq!(opt_i64(&o, "e"), None);
        assert_eq!(opt_i64(&o, "f"), None);
        assert_eq!(opt_i64(&o, "h"), None);
        assert_eq!(opt_i64(&o, "g"), Some(i64::MAX));
        assert_eq!(opt_i32(&o, "g"), Some(i64::from(i32::MAX)));
        assert_eq!(opt_bool(&o, "d"), Some(true));
        assert_eq!(opt_bool(&o, "a"), None);
        assert_eq!(opt_str(&o, "a").as_deref(), Some("5"));
        assert_eq!(opt_str(&o, "e"), None);
        assert_eq!(take("héllo", 2), "hé");
    }
}
