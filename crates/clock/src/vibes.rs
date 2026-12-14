//! The five vibration patterns, with 0.20.4's exact timings (`Vibes` in `Wake.kt`). Each is Android's waveform
//! form: off, on, off, on... in ms, repeating from the start.

use crate::words::w;

/// A vibration pattern.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vibe {
    /// `pulse` (the default)
    Pulse,
    /// `heartbeat`
    Heartbeat,
    /// `long`
    Long,
    /// `rapid`
    Rapid,
    /// `rising`
    Rising,
}

impl Vibe {
    /// Every pattern, in Settings' order.
    pub const ALL: [Vibe; 5] = [
        Vibe::Pulse,
        Vibe::Heartbeat,
        Vibe::Long,
        Vibe::Rapid,
        Vibe::Rising,
    ];

    /// Its setting value (`vibration`, and an alarm's `pattern`).
    pub fn key(self) -> &'static str {
        match self {
            Vibe::Pulse => "pulse",
            Vibe::Heartbeat => "heartbeat",
            Vibe::Long => "long",
            Vibe::Rapid => "rapid",
            Vibe::Rising => "rising",
        }
    }

    /// The pattern a setting value names.
    pub fn parse(s: &str) -> Option<Vibe> {
        Vibe::ALL.into_iter().find(|v| v.key() == s)
    }

    /// The pattern a value names, or Pulse for anything else (as 0.20.4).
    pub fn or_pulse(s: &str) -> Vibe {
        Vibe::parse(s).unwrap_or(Vibe::Pulse)
    }

    /// Its name ("Heartbeat").
    pub fn name(self) -> String {
        w(match self {
            Vibe::Pulse => "clk_vibe_pulse",
            Vibe::Heartbeat => "clk_vibe_heartbeat",
            Vibe::Long => "clk_vibe_long",
            Vibe::Rapid => "clk_vibe_rapid",
            Vibe::Rising => "clk_vibe_rising",
        })
    }

    /// The timings (ms: off, on, off, on...), repeating from the start. `amplitude`: the phone can vibrate
    /// softer and harder (Rising grows stronger then; otherwise it grows longer).
    pub fn timings(self, amplitude: bool) -> &'static [i64] {
        match self {
            Vibe::Pulse => &[0, 600, 400, 600, 1200],
            Vibe::Heartbeat => &[0, 110, 120, 160, 900],
            Vibe::Long => &[0, 1500, 900],
            Vibe::Rapid => &[0, 180, 180],
            Vibe::Rising if amplitude => &[0, 400, 300, 400, 300, 400, 300, 700, 900],
            Vibe::Rising => &[0, 300, 400, 500, 400, 800, 900],
        }
    }

    /// How strong each step is (0 to 255), for Rising on a phone with amplitude control; `None` otherwise.
    pub fn amplitudes(self, amplitude: bool) -> Option<&'static [i32]> {
        match self {
            Vibe::Rising if amplitude => Some(&[0, 60, 0, 120, 0, 190, 0, 255, 0]),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_five_patterns() {
        assert_eq!(
            Vibe::ALL.map(Vibe::key),
            ["pulse", "heartbeat", "long", "rapid", "rising"]
        );
        assert_eq!(
            Vibe::ALL.map(Vibe::name),
            ["Pulse", "Heartbeat", "Long", "Rapid", "Rising"]
        );
        assert_eq!(Vibe::or_pulse("earthquake"), Vibe::Pulse);
        assert_eq!(Vibe::Heartbeat.timings(true), &[0, 110, 120, 160, 900]);
        for v in Vibe::ALL {
            if let Some(a) = v.amplitudes(true) {
                assert_eq!(a.len(), v.timings(true).len());
            }
            assert_eq!(v.timings(false).first(), Some(&0));
        }
        assert_eq!(Vibe::Rising.amplitudes(false), None);
        assert_eq!(Vibe::Pulse.amplitudes(true), None);
    }
}
