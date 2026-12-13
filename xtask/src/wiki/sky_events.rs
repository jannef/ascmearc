//! The sky's events (#3381): the moons' orbits, the events of the years around the start of a
//! run, and how often each comes in a century.

use ascmearc_core::content::Content;
use ascmearc_core::light::almanac;
use ascmearc_core::light::events::{self, Eclipse, SkyEvent};
use ascmearc_core::messages::english_msg;
use ascmearc_core::time::{DAY, GameTime, YEAR};
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[
    ("moon-orbits.md", orbits),
    ("sky-events.md", foretold),
    ("sky-event-counts.md", counts),
];

/// The first year the almanac lists: the year runs begin in.
const FROM_YEAR: u64 = 1444;
/// How many years it lists, day by day.
const YEARS: u64 = 3;
/// How many years the counts cover, from [`FROM_YEAR`].
const CENTURY: u64 = 100;

/// Each moon's orbit.
pub(super) fn orbits(content: &Content) -> String {
    let sky = content.sky();
    if sky.moons.is_empty() {
        return "There are no moons.\n".into();
    }
    let mut out = String::from(
        "| Moon | Distance | Width in the sky | Path's tilt | Nodes go round in |\n\
         |---|---:|---:|---:|---:|\n",
    );
    for moon in &sky.moons {
        let nodes = match moon.node_period_days {
            0 => "never".to_string(),
            d => format!("{d} days"),
        };
        let _ = writeln!(
            out,
            "| {} | {} world radii | {:.2}° | {}° | {nodes} |",
            capital(&moon.name),
            moon.distance,
            moon.diameter(sky),
            moon.inclination,
        );
    }
    let _ = writeln!(
        out,
        "\nThe sun is {:.2}° wide. Two moons meet when they stand within {}° of each other; the \
         great alignment holds while every moon stands within {}° of the line through the sun.",
        sky.sun_diameter, sky.conjunction, sky.alignment
    );
    out
}

/// Every day of [`YEARS`] years from [`FROM_YEAR`] with an event, and what happens.
pub(super) fn foretold(content: &Content) -> String {
    let mut out = String::from("| Day | What happens |\n|---|---|\n");
    let mut any = false;
    for (time, events) in days(content, FROM_YEAR, YEARS) {
        any = true;
        let words: Vec<String> = (events.into_iter())
            .map(|e| english_msg(content, &almanac::told(content, e)))
            .collect();
        let _ = writeln!(
            out,
            "| {} | {} |",
            content.calendar().full_date(time),
            words.join(" ")
        );
    }
    if !any {
        return "Nothing happens in the sky in these years.\n".into();
    }
    out
}

/// How many days of a century from [`FROM_YEAR`] have each kind of event.
pub(super) fn counts(content: &Content) -> String {
    let sky = content.sky();
    let mut tally: BTreeMap<(u8, String), u32> = BTreeMap::new();
    for (_, events) in days(content, FROM_YEAR, CENTURY) {
        for event in events {
            let name = |i: u8| capital(&sky.moons[usize::from(i)].name);
            let (order, what) = match event {
                SkyEvent::SolarEclipse { moon, kind } => (
                    0,
                    format!("{} eclipse of the sun by {}", kind_word(kind), name(moon)),
                ),
                SkyEvent::LunarEclipse { moon, kind } => (
                    1,
                    format!("{} eclipse of {}", kind_word(kind), name(moon)),
                ),
                SkyEvent::Conjunction { near, far, occults } => (
                    2,
                    match occults {
                        true => format!("{} passes before {}", name(near), name(far)),
                        false => format!("{} and {} meet", name(near), name(far)),
                    },
                ),
                SkyEvent::Alignment => (3, "The great alignment".to_string()),
            };
            *tally.entry((order, what)).or_default() += 1;
        }
    }
    if tally.is_empty() {
        return "Nothing happens in the sky.\n".into();
    }
    let mut out = format!(
        "| Event | Days in {CENTURY} years |\n|---|---:|\n"
    );
    for ((_, what), n) in tally {
        let _ = writeln!(out, "| {what} | {n} |");
    }
    out
}

/// Each day of `years` years from the start of `from` with any event, and its events.
fn days(content: &Content, from: u64, years: u64) -> Vec<(GameTime, Vec<SkyEvent>)> {
    let start = (from - 1) * YEAR;
    (0..years * YEAR / DAY)
        .map(|d| GameTime::from_seconds(start + d * DAY))
        .map(|t| (t, events::on_day(t, content.sky())))
        .filter(|(_, e)| !e.is_empty())
        .collect()
}

fn kind_word(kind: Eclipse) -> &'static str {
    match kind {
        Eclipse::Partial => "Partial",
        Eclipse::Annular => "Annular",
        Eclipse::Total => "Total",
    }
}

/// `name` with its first letter in capitals ("the Moon" is "The Moon").
pub(super) fn capital(name: &str) -> String {
    let mut chars = name.chars();
    chars.next().map_or(String::new(), |c| {
        c.to_uppercase().chain(chars).collect()
    })
}
