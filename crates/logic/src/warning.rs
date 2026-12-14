//! The warning card on the Alarms tab (the handover's §6.3): shown only while at least one alarm is on and something
//! would stop it ringing, worst first. Fix it opens the right Android page (or asks), and the card checks again when
//! the app comes back.

use crate::phone::Phone;

/// Something that would stop alarms ringing, worst first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Problem {
    /// Notifications are off for Clock.
    Notifications,
    /// The ringing kind is turned off in Android.
    Ringing,
    /// Exact alarms aren't allowed ("Alarms and reminders").
    Exact,
    /// Full-screen alarms aren't allowed.
    FullScreen,
    /// The alarm volume is at 0.
    Volume,
    /// Battery saving restricts Clock.
    Battery,
}

impl Problem {
    /// Its one plain line.
    pub fn line(self) -> String {
        crate::w(match self {
            Problem::Notifications => "clk_warn_notifications",
            Problem::Ringing => "clk_warn_ringing",
            Problem::Exact => "clk_warn_exact",
            Problem::FullScreen => "clk_warn_full_screen",
            Problem::Volume => "clk_warn_volume",
            Problem::Battery => "clk_warn_battery",
        })
    }
}

/// Everything wrong now, worst first.
pub fn problems(phone: &dyn Phone) -> Vec<Problem> {
    let mut out = Vec::new();
    if !phone.notifications_allowed() {
        out.push(Problem::Notifications);
    } else if phone.channel_blocked("ringing") {
        out.push(Problem::Ringing);
    }
    if !phone.exact_allowed() {
        out.push(Problem::Exact);
    }
    if !phone.full_screen_allowed() {
        out.push(Problem::FullScreen);
    }
    if phone.alarm_volume().0 <= 0 {
        out.push(Problem::Volume);
    }
    if phone.battery_restricted() {
        out.push(Problem::Battery);
    }
    out
}

/// The card: its line and the "1 more thing to fix" line, or None when nothing's wrong or no alarm is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    /// The worst problem.
    pub worst: Problem,
    /// Its line.
    pub line: String,
    /// "1 more thing to fix", or "".
    pub more: String,
}

/// The card for these problems, when any alarm is on.
pub fn card(problems: &[Problem], any_on: bool) -> Option<Card> {
    if !any_on {
        return None;
    }
    let worst = *problems.first()?;
    Some(Card {
        worst,
        line: worst.line(),
        more: plenty_ui::warning::more_line(problems.len().saturating_sub(1)),
    })
}

/// What Fix it does for a problem: opens a page or asks. Gives a message to show when there's no page for it.
pub fn fix(phone: &dyn Phone, p: Problem) -> Option<String> {
    match p {
        Problem::Notifications => {
            phone.ask("notifications");
            None
        }
        Problem::Ringing => {
            phone.open_page("channel:ringing");
            None
        }
        Problem::Exact => {
            phone.open_page("exact_alarms");
            None
        }
        Problem::FullScreen => {
            phone.open_page("full_screen");
            None
        }
        // Android's Sound settings, and where to look there
        Problem::Volume => {
            phone.open_page("sound");
            Some(crate::w("clk_warn_volume_fix"))
        }
        Problem::Battery => {
            phone.open_page("battery");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::Fake;

    #[test]
    fn worst_first_and_only_with_an_alarm_on() {
        let phone = Fake::new();
        assert!(problems(&phone).is_empty());
        assert!(card(&problems(&phone), true).is_none());
        phone.battery.set(true);
        phone.full_screen.set(false);
        phone.volume.set(0);
        let p = problems(&phone);
        assert_eq!(
            p,
            vec![Problem::FullScreen, Problem::Volume, Problem::Battery]
        );
        let c = card(&p, true).unwrap();
        assert_eq!(c.worst, Problem::FullScreen);
        assert_eq!(
            c.line,
            "Clock can't show alarms over your lock screen. Allow it so they ring when the phone is locked."
        );
        assert_eq!(c.more, "2 more things to fix");
        assert!(card(&p, false).is_none(), "no alarm on: no card");
        phone.notifications.set(false);
        phone.ringing_blocked.set(true);
        phone.exact.set(false);
        let p = problems(&phone);
        assert_eq!(p[0], Problem::Notifications);
        assert!(
            !p.contains(&Problem::Ringing),
            "notifications off covers the channel"
        );
        assert_eq!(p[1], Problem::Exact);
        phone.notifications.set(true);
        assert_eq!(problems(&phone)[0], Problem::Ringing);
        assert_eq!(card(&[Problem::Exact], true).unwrap().more, "");
    }

    #[test]
    fn fix_it_opens_the_right_page() {
        let phone = Fake::new();
        for p in [
            Problem::Notifications,
            Problem::Ringing,
            Problem::Exact,
            Problem::FullScreen,
            Problem::Battery,
        ] {
            assert!(fix(&phone, p).is_none());
        }
        assert!(fix(&phone, Problem::Volume).is_some());
        assert_eq!(
            *phone.opened.borrow(),
            vec![
                "ask:notifications",
                "channel:ringing",
                "exact_alarms",
                "full_screen",
                "battery",
                "sound"
            ]
        );
    }
}
