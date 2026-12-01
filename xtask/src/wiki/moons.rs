//! The moons.

use super::sight::percent_of_full;
use ascmearc_core::content::Content;
use ascmearc_core::light::Moon;
use ascmearc_core::time::{DAY, GameTime};
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[("moons.md", moons)];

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
        let first = (moon.period_days - moon.phase_offset_days) % moon.period_days;
        let first = GameTime::from_seconds(u64::from(first) * DAY);
        let _ = writeln!(
            out,
            "| {} | {} days | {size} | about {}% of full light | {} |",
            moon.name,
            moon.period_days,
            percent_of_full(Moon::brightest(moon).luma()),
            content.calendar().full_date(first)
        );
    }
    out
}
