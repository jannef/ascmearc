//! The sun's day through the year, the sky's light indoors, and the moons.

use super::sight::percent_of_full;
use ascmearc_simulation::content::Content;
use ascmearc_simulation::light::{Moon, Sun};
use ascmearc_simulation::time::{DAY, GameTime, MINUTE};
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[
    ("daylight.md", daylight),
    ("indoors.md", indoors),
    ("moons.md", moons),
];

/// The sun on the 21st of each month: when it rises and sets, how long it is up, and how high
/// it stands at noon.
pub(super) fn daylight(content: &Content) -> String {
    let sky = content.sky();
    let mut out = String::from(
        "| Day | Sunrise | Sunset | Sun up | Sun at noon |\n|---|---:|---:|---:|---:|\n",
    );
    let clock = |t: GameTime| format!("{:02}:{:02}", t.hour(), t.minute());
    for month in 1..=12 {
        let midnight = GameTime::from_calendar(1, month, 21, 0, 0).expect("a valid date");
        let noon = GameTime::from_calendar(1, month, 21, 12, 0).expect("a valid date");
        let height = Sun::at(noon, sky).elevation;
        let day = content.calendar().date(midnight);
        let rise = Sun::next_rise(midnight, sky).filter(|t| t.day() == 21);
        let set = rise.and_then(|r| Sun::next_set(r, sky));
        let (rise, set, up) = match (rise, set) {
            (Some(r), Some(s)) => {
                let minutes = s.since(r).as_seconds() / MINUTE;
                (
                    clock(r),
                    clock(s),
                    format!("{} h {:02} min", minutes / 60, minutes % 60),
                )
            }
            _ if Sun::at(noon, sky).is_up() => ("-".into(), "-".into(), "all day".into()),
            _ => ("-".into(), "-".into(), "never".into()),
        };
        let _ = writeln!(
            out,
            "| {day} | {rise} | {set} | {up} | {:.1}° |",
            f64::from(height) / 10.0
        );
    }
    out
}

/// How much of the light outside reaches each step into a roofed room (`[indoors]`).
pub(super) fn indoors(content: &Content) -> String {
    let rule = content.sky().indoors;
    if rule.reach == 0 {
        return "No light from outside comes in under a roof.\n".into();
    }
    let mut out = String::from("| Steps in | Light from outside |\n|---:|---:|\n");
    let mut kept = 100u32;
    for step in 1..=rule.reach {
        kept = kept * u32::from(rule.keep) / 100;
        let _ = writeln!(out, "| {step} | {kept}% |");
    }
    out
}

pub(super) fn moons(content: &Content) -> String {
    if content.moons().is_empty() {
        return "There are no moons: nights are dark.\n".into();
    }
    let mut out = String::from(
        "| Moon | From new moon to new moon | Size | Light when full and high | First new moon |\n\
         |---|---:|---|---:|---|\n",
    );
    for moon in content.moons() {
        let size = if moon.size == 100 {
            "standard".to_string()
        } else {
            format!("{}% of the standard", moon.size)
        };
        let offset = u64::from(moon.phase_offset_days) * DAY;
        let first =
            GameTime::from_seconds((moon.period() - offset % moon.period()) % moon.period());
        let cycle = match moon.period_hours {
            0 => format!("{} days", moon.period_days),
            h => format!("{} days {h} hours", moon.period_days),
        };
        let light = match Moon::brightest(moon).luma() {
            0 => "none".to_string(),
            luma => format!("about {}% of full light", percent_of_full(luma)),
        };
        let _ = writeln!(
            out,
            "| {} | {cycle} | {size} | {light} | {} |",
            super::util::capital(&moon.name),
            content.calendar().full_date(first)
        );
    }
    out
}
