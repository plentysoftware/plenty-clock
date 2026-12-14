//! The two home-screen widgets (0.20.4's `ClockWidget` and `WorldWidget`, drawn by the shell's `PlentyWidget` from
//! the app's layouts), and the icon's shortcuts (0.20.4's ids: `new_alarm`, `stopwatch`, `nightstand`, then
//! `timer_0` and `timer_1` for the first two saved timers).

use std::path::Path;

use clock_logic::keep::Clock;
use clock_logic::phone::Phone;
use clock_logic::w;
use plenty_shell::widget::WidgetView;

use crate::AppPhone;

/// 0.20.4's widget class names (kept, so placed widgets stay).
pub const CLOCK_WIDGET: &str = "org.plentysoftware.clock.ClockWidget";
/// The world clock widget's.
pub const WORLD_WIDGET: &str = "org.plentysoftware.clock.WorldWidget";

/// The next alarm's line on the clock widget: "⏰ Tue 6:00 am · Work", or "No alarms on".
pub fn next_line(phone: &dyn Phone, clock: &Clock) -> String {
    let rings = clock_logic::plan::rings(phone, clock);
    match clock_logic::plan::next_alarm(&rings) {
        Some(r) => {
            let (aid, _) = clock_logic::plan::alarm_id(&r.id);
            let when =
                clock::schedule::day_and_time(r.at, &clock_logic::plan::tz(phone), clock.state.h24);
            let label = clock
                .alarm(aid)
                .map(|a| a.label.trim().to_string())
                .unwrap_or_default();
            if label.is_empty() {
                format!("\u{23F0} {when}")
            } else {
                format!("\u{23F0} {when} · {label}")
            }
        }
        None => w("clk_no_alarms_on"),
    }
}

/// The widget style's colours: (background, text, quieter text), as ARGB.
/// Match the app keeps 0.20.4's rounded dark card (no background colour: None).
pub fn colours(style: i32) -> (Option<u32>, u32, u32) {
    match style {
        1 => (Some(0xF2FF_FFFF), 0xFF1C_1C1E, 0xFF5A_5F66),
        2 => (Some(0xF212_1212), 0xFFFF_FFFF, 0xCCFF_FFFF),
        _ => (None, 0xFFFF_FFFF, 0xCCFF_FFFF),
    }
}

fn with_background(v: WidgetView, bg: Option<u32>) -> WidgetView {
    // Light and Dark: the rounded card in their colour (res/drawable/clk_widget_bg_light.xml and _dark.xml)
    match bg {
        Some(0xF2FF_FFFF) => v.background_drawable("clk_widget_root", "clk_widget_bg_light"),
        Some(_) => v.background_drawable("clk_widget_root", "clk_widget_bg_dark"),
        None => v,
    }
}

/// A widget's view: `provider` is its class.
pub fn view(phone: &dyn Phone, files: Option<&Path>, provider: &str) -> Option<WidgetView> {
    let clock = Clock::open(phone, files);
    let style = if phone.unlocked() {
        crate::load_saved(files).shared.choices.widget_style
    } else {
        0
    };
    let (bg, text, quiet) = colours(style);
    if provider == WORLD_WIDGET {
        let cities = clock.cities();
        let mut v = with_background(WidgetView::new("clk_widget_world"), bg)
            .open("clk_widget_root", "world")
            .shown("clk_world_empty", cities.is_empty())
            .text("clk_world_empty", &w("clk_widget_world_empty"))
            .text_colour("clk_world_empty", quiet);
        for n in 1..=3 {
            let row = format!("clk_world_{n}");
            match cities.get(n - 1) {
                Some((_, c)) => {
                    v = v
                        .shown(&row, true)
                        .text(&format!("{row}_name"), &c.name)
                        .text_colour(&format!("{row}_name"), quiet)
                        .zone(&format!("{row}_time"), &c.zone)
                        .text_colour(&format!("{row}_time"), text);
                }
                None => v = v.shown(&row, false),
            }
        }
        return Some(v);
    }
    Some(
        with_background(WidgetView::new("clk_widget_clock"), bg)
            .open("clk_widget_root", "alarms")
            .text_colour("clk_widget_time", text)
            .text_colour("clk_widget_date", quiet)
            .text("clk_widget_next", &next_line(phone, &clock))
            .text_colour("clk_widget_next", quiet),
    )
}

/// The icon's shortcuts: New alarm, Stopwatch, Nightstand, then the first two saved timers ("Eggs · 7 min").
pub fn shortcuts(phone: &dyn AppPhone, clock: &Clock) {
    let mut list = vec![
        (
            "new_alarm".to_string(),
            w("clk_shortcut_new_alarm"),
            "clk_ic_alarm".to_string(),
            "new_alarm".to_string(),
        ),
        (
            "stopwatch".into(),
            w("clk_shortcut_stopwatch"),
            "clk_ic_stopwatch".into(),
            "stopwatch".into(),
        ),
        (
            "nightstand".into(),
            w("clk_shortcut_nightstand"),
            "clk_ic_moon".into(),
            "nightstand".into(),
        ),
    ];
    for (n, (_, p)) in clock.presets().iter().take(2).enumerate() {
        let words: String = clock_logic::timers::preset_words(p)
            .chars()
            .take(24)
            .collect();
        list.push((
            format!("timer_{n}"),
            words,
            "clk_ic_timer".into(),
            format!("timer_{n}"),
        ));
    }
    phone.set_shortcuts(&list);
}

#[cfg(test)]
mod tests {
    #[test]
    fn styles() {
        assert_eq!(super::colours(0).0, None);
        assert_eq!(super::colours(1).1, 0xFF1C1C1E);
    }
}
