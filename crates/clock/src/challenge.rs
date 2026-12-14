//! Prove you're awake (0.20.4's `Words` in `Wake.kt` and `Challenge.kt`): before an alarm stops, type a plain
//! everyday word shown on the screen, or shake the phone. Never maths.

use crate::words::{fill, w};

/// 0.20.4's 120 words exactly as written: plain, ten letters or fewer, nothing rude or sad. "garden" is written
/// twice, so there are 119 different words ([`words`]).
pub const WORDS_AS_WRITTEN: [&str; 120] = [
    "apple",
    "ball",
    "bat",
    "dog",
    "cat",
    "sister",
    "brother",
    "girlfriend",
    "boyfriend",
    "light",
    "pencil",
    "banana",
    "orange",
    "garden",
    "window",
    "kitchen",
    "pillow",
    "blanket",
    "coffee",
    "butter",
    "bread",
    "cheese",
    "rocket",
    "planet",
    "ocean",
    "river",
    "mountain",
    "forest",
    "flower",
    "sunshine",
    "rainbow",
    "cloud",
    "summer",
    "winter",
    "autumn",
    "spring",
    "morning",
    "breakfast",
    "sandwich",
    "guitar",
    "piano",
    "drum",
    "bicycle",
    "scooter",
    "train",
    "truck",
    "tractor",
    "garage",
    "bucket",
    "ladder",
    "hammer",
    "basket",
    "jacket",
    "shoes",
    "socks",
    "button",
    "ribbon",
    "candle",
    "mirror",
    "carpet",
    "table",
    "chair",
    "sofa",
    "school",
    "teacher",
    "doctor",
    "nurse",
    "farmer",
    "painter",
    "kitten",
    "puppy",
    "rabbit",
    "turtle",
    "penguin",
    "dolphin",
    "koala",
    "kangaroo",
    "wombat",
    "parrot",
    "eagle",
    "beach",
    "island",
    "castle",
    "bridge",
    "market",
    "library",
    "picnic",
    "holiday",
    "birthday",
    "present",
    "family",
    "friend",
    "mother",
    "father",
    "grandma",
    "grandpa",
    "cousin",
    "neighbour",
    "number",
    "letter",
    "paper",
    "notebook",
    "ruler",
    "marble",
    "puzzle",
    "kite",
    "balloon",
    "cookie",
    "pancake",
    "honey",
    "lemon",
    "carrot",
    "potato",
    "tomato",
    "toast",
    "teapot",
    "garden",
    "sunrise",
    "pumpkin",
    "lizard",
];

/// The different words, in 0.20.4's order (as its `.distinct()`).
pub fn words() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::with_capacity(WORDS_AS_WRITTEN.len());
    for word in WORDS_AS_WRITTEN {
        if !out.contains(&word) {
            out.push(word);
        }
    }
    out
}

/// A word, picked by `random` (any number from the phone's random source), never the same as `not` (the last
/// one shown, so it isn't the same twice running).
pub fn pick(random: u64, not: Option<&str>) -> &'static str {
    let list = words();
    let n = list.len() as u64;
    if n == 0 {
        return "";
    }
    let i = random % n;
    let word = list.get(i as usize).copied().unwrap_or_default();
    if Some(word) == not && n > 1 {
        list.get(((i + 1) % n) as usize)
            .copied()
            .unwrap_or_default()
    } else {
        word
    }
}

/// What was typed matches the word, ignoring capitals and spaces at the ends.
pub fn matches(word: &str, typed: &str) -> bool {
    typed.trim().to_lowercase() == word.trim().to_lowercase()
}

/// The word spelt out for a screen reader: "The word is k o a l a".
pub fn spoken(word: &str) -> String {
    let letters: Vec<String> = word.chars().map(String::from).collect();
    fill("clk_challenge_word_is", &[&letters.join(" ")])
}

/// The least shakes the ringing screen asks for.
pub const MIN_SHAKES: i64 = 5;
/// The most the ringing screen asks for (Settings allow up to 200, but 0.20.4's screen stops at 100).
pub const MAX_SHAKES_ASKED: i64 = 100;

/// The shakes needed for Settings' `shakes`.
pub fn shakes_needed(setting: i64) -> i64 {
    setting.clamp(MIN_SHAKES, MAX_SHAKES_ASKED)
}

/// "12 of 30 shakes".
pub fn shakes_words(done: i64, needed: i64) -> String {
    fill(
        "clk_challenge_shakes",
        &[&done.min(needed).max(0).to_string(), &needed.to_string()],
    )
}

/// What an alarm asks before it stops: "type", "shake" or "off" (its own choice, else Settings').
pub fn for_alarm(alarm_challenge: &str, settings_challenge: &str) -> &'static str {
    let c = if alarm_challenge == crate::record::DEFAULT {
        settings_challenge
    } else {
        alarm_challenge
    };
    match c {
        "type" => "type",
        "shake" => "shake",
        _ => "off",
    }
}

/// "Not quite. Have another go."
pub fn wrong_words() -> String {
    w("clk_challenge_wrong")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words() {
        assert_eq!(WORDS_AS_WRITTEN.len(), 120);
        let list = words();
        assert_eq!(list.len(), 119);
        assert!(list
            .iter()
            .all(|w| w.len() <= 10 && w.bytes().all(|c| c.is_ascii_lowercase())));
        assert_eq!(list.first(), Some(&"apple"));
        assert_eq!(list.last(), Some(&"lizard"));
    }

    #[test]
    fn picking() {
        let list = words();
        for r in 0..500u64 {
            let w = pick(r, None);
            assert!(list.contains(&w));
            assert_ne!(pick(r, Some(w)), w);
        }
        assert_eq!(pick(0, None), "apple");
        assert_eq!(pick(0, Some("apple")), "ball");
        assert_eq!(pick(118, Some("lizard")), "apple");
        assert!(!pick(u64::MAX, None).is_empty());
    }

    #[test]
    fn typing() {
        assert!(matches("koala", " Koala "));
        assert!(matches("koala", "KOALA"));
        assert!(!matches("koala", "koal"));
        assert!(!matches("koala", "ko ala"));
        assert_eq!(spoken("koala"), "The word is k o a l a");
        assert_eq!(wrong_words(), "Not quite. Have another go.");
    }

    #[test]
    fn shaking() {
        assert_eq!(shakes_needed(30), 30);
        assert_eq!(shakes_needed(1), 5);
        assert_eq!(shakes_needed(200), 100);
        assert_eq!(shakes_words(12, 30), "12 of 30 shakes");
        assert_eq!(shakes_words(40, 30), "30 of 30 shakes");
    }

    #[test]
    fn which_challenge() {
        assert_eq!(for_alarm("default", "type"), "type");
        assert_eq!(for_alarm("default", "off"), "off");
        assert_eq!(for_alarm("shake", "type"), "shake");
        assert_eq!(for_alarm("off", "type"), "off");
        assert_eq!(for_alarm("default", "maths"), "off");
    }
}
