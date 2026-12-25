//! Weather: the chances by month, what each weather does, snow, and the leaves' year.

use super::order;
use super::util::word;
use ascmearc_simulation::content::{AirDef, CampaignKind, Content, Trait, YearDef};
use ascmearc_simulation::light::{Sky, Sun};
use ascmearc_simulation::time::GameTime;
use ascmearc_simulation::weather::{Clouds, Conditions, Weather};
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[
    ("weather.md", weather_chances),
    ("weather-effects.md", weather_effects),
    ("snow-falls.md", snow_falls),
    ("snow-depths.md", snow_depths),
    ("leaves.md", leaves),
    ("weather-overrides.md", weather_overrides),
    ("fliers.md", fliers),
];

/// Tenths of a millimetre (µm / 100) as the wiki writes them: `1.5 mm`, `6 mm`.
fn mm(um: u64) -> String {
    let tenths = (um + 50) / 100;
    match tenths % 10 {
        0 => format!("{} mm", tenths / 10),
        t => format!("{}.{t} mm", tenths / 10),
    }
}

/// The creatures that fly, and so touch neither the ground nor the water (the trait
/// `airborne`; the terrain page's "Flying"), by name.
pub(super) fn fliers(content: &Content) -> String {
    let mut fliers: Vec<&str> = (order::creatures(content).into_iter())
        .filter(|(_, c)| c.traits.has(Trait::Airborne))
        .map(|(_, c)| c.name.as_str())
        .collect();
    fliers.dedup();
    match fliers.is_empty() {
        true => "Nothing flies.\n".to_string(),
        false => format!("Creatures that fly: {}.\n", fliers.join(", ")),
    }
}

/// How much snow falls, and how it settles and melts.
pub(super) fn snow_falls(content: &Content) -> String {
    let Some(snow) = content.climate().snow() else {
        return "It never snows.\n".to_string();
    };
    let mut out = String::from(
        "| Weather in the cold | Water an hour | Snow an hour, as it falls |\n|---|---:|---:|\n",
    );
    for (name, water) in [
        ("Light snow (rain)", snow.light),
        ("Heavy snow (heavy rain)", snow.heavy),
    ] {
        let deep = u64::from(water) * 1000 / u64::from(snow.fresh.max(1));
        let _ = writeln!(out, "| {name} | {} | {} |", mm(u64::from(water)), mm(deep));
    }
    let _ = writeln!(
        out,
        "\nRain falls as snow at or below {} °C. Lying snow settles: each hour its density \
         closes {}% of the gap to settled snow's, which lies {}% as deep as fresh snow. Above \
         0 °C it melts {} of water a day for every degree of warmth. Blood is hidden once {} cm \
         of snow has fallen on it.",
        snow.snow_below,
        snow.settle,
        u32::from(snow.fresh) * 100 / u32::from(snow.settled.max(1)),
        mm(u64::from(snow.melt)),
        snow.buries,
    );
    if snow.tread > 0 {
        let _ = writeln!(
            out,
            "\nEach step packs the snow it lands in, keeping all its water: its density \
             closes {}% of the gap to firmly trodden snow's, which lies {}% as deep as fresh snow. \
             Snow that fell since the clock last struck the hour is not packed yet.",
            snow.tread,
            u32::from(snow.fresh) * 100 / u32::from(snow.packed.max(1)),
        );
    }
    out
}

/// What each depth of snow does to a step, and how it looks.
pub(super) fn snow_depths(content: &Content) -> String {
    let Some(snow) = content.climate().snow() else {
        return String::new();
    };
    let mut out = String::from("| Snow | From | A step takes |\n|---|---:|---|\n");
    for band in &snow.band {
        let mut name = band.word.clone();
        if let Some(first) = name.get_mut(..1) {
            first.make_ascii_uppercase();
        }
        let step = match band.step {
            0 => "as long as on bare ground".to_string(),
            n => format!("{n}% longer"),
        };
        let _ = writeln!(out, "| {name} ground | {} cm | {step} |", band.from);
    }
    out
}

/// The runs whose middle date of each phase of the leaves the wiki gives.
const LEAF_RUNS: u64 = 9;

/// The leaves' year: what brings each phase, and the day it begins for a tree of middling
/// lateness (the earlier of the two middle prototypes) in a typical year (the middle one of
/// [`LEAF_RUNS`] runs' second year).
pub(super) fn leaves(content: &Content) -> String {
    use ascmearc_simulation::leaves::{Phase, year};
    let Some(def) = content.climate().leaves() else {
        return "The trees keep their leaves all year.\n".to_string();
    };
    let years: Vec<_> = (1..=LEAF_RUNS)
        .map(|seed| {
            year(
                seed,
                GameTime::from_calendar(2, 6, 1, 0, 0).expect("a date"),
                content,
                ascmearc_simulation::leaves::PROTOTYPES / 2 - 1,
            )
        })
        .collect();
    let mut out = String::from("| Leaves | Begin when | In a typical year |\n|---|---|---|\n");
    let rows = [
        (
            Phase::Buds,
            "Buds",
            format!("{} degree-days of warmth", def.buds),
        ),
        (
            Phase::MouseEar,
            "Mouse-ear: the first leaves",
            format!("{} degree-days of warmth", def.mouse_ear),
        ),
        (
            Phase::Fresh,
            "Fresh green: full leaf",
            format!("{} degree-days of warmth", def.fresh),
        ),
        (
            Phase::Summer,
            "Summer green",
            format!("{} degree-days of warmth", def.summer),
        ),
        (
            Phase::Ruska,
            "Ruska: yellow, orange, and red",
            format!("{} degree-days of cold", def.ruska),
        ),
        (
            Phase::Thinning,
            "Half bare",
            format!("{} degree-days of cold", def.thinning),
        ),
        (
            Phase::Bare,
            "Bare",
            format!("{} degree-days of cold", def.bare),
        ),
    ];
    for (phase, name, when) in rows {
        // The day of the year each run's tree enters the phase (the autumn's bare, not the
        // winter's), the middle one of them.
        let mut days: Vec<u64> = (years.iter())
            .filter_map(|y| y.iter().rev().find(|(p, _)| *p == phase))
            .map(|(_, t)| t.seconds() / ascmearc_simulation::time::DAY)
            .collect();
        days.sort_unstable();
        let date = match days.get(days.len() / 2) {
            Some(&day) => {
                let t = GameTime::from_seconds(day * ascmearc_simulation::time::DAY);
                format!("{} {}", content.calendar().month_name(t), t.day())
            }
            None => "never".to_string(),
        };
        let _ = writeln!(out, "| {name} | {when} | {date} |");
    }
    let _ = writeln!(
        out,
        "\nWarmth counts the degrees above {} °C, hour by hour, from midwinter. Cold counts the \
         degrees below {} °C, from the first day after midsummer with less than {} h {} min of \
         sun. Each tree and bush follows one of {} timings, from early to late, by chance and where \
         it stands: the earliest needs {}% less of each, the latest {}% more.",
        def.warm_above,
        def.cool_below,
        def.ruska_day / 60,
        def.ruska_day % 60,
        ascmearc_simulation::leaves::PROTOTYPES,
        def.spread,
        def.spread,
    );
    out
}

/// The weather the campaigns set for spans of the calendar (`[[weather_override]]`): when, and
/// what each sets.
pub(super) fn weather_overrides(content: &Content) -> String {
    let mut out = String::from("| From | Until | Year | Weather | Air |\n|---|---|---|---|---|\n");
    let campaigns = (content.campaigns().iter()).filter(|c| c.kind == CampaignKind::Campaign);
    for o in campaigns.flat_map(|c| &c.weather_override) {
        let year = match &o.year {
            None => "Every year".to_string(),
            Some(YearDef::Word(_)) => "The year you set out".to_string(),
            Some(YearDef::Number(y)) => y.to_string(),
        };
        let sky = o
            .sky
            .map_or("As usual".to_string(), |w| word(w.name(), "Bare"));
        let air = match o.air {
            None
            | Some(AirDef {
                min: None,
                max: None,
            }) => "As usual".to_string(),
            Some(AirDef {
                min: None,
                max: Some(max),
            }) => format!("At most {max} °C"),
            Some(AirDef {
                min: Some(min),
                max: None,
            }) => format!("At least {min} °C"),
            Some(AirDef {
                min: Some(min),
                max: Some(max),
            }) => format!("{min} to {max} °C"),
        };
        let _ = writeln!(out, "| {} | {} | {year} | {sky} | {air} |", o.from, o.until);
    }
    out
}

/// The chance of each weather in each month.
pub(super) fn weather_chances(content: &Content) -> String {
    let mut out = String::from("| Month |");
    for w in Weather::ALL {
        let _ = write!(out, " {} |", word(w.name(), "Bare"));
    }
    out.push_str("\n|---|---:|---:|---:|---:|\n");
    for month in 1..=12 {
        let time = GameTime::from_calendar(1, month, 1, 0, 0).expect("a valid date");
        let _ = write!(out, "| {} |", content.calendar().month_name(time));
        for chance in content.climate().chances(month as usize - 1) {
            let _ = write!(out, " {chance}% |");
        }
        out.push('\n');
    }
    out
}

/// A share of `of` in whole percent, rounded.
fn share(part: u16, of: u16) -> u32 {
    (u32::from(part) * 100 + u32::from(of) / 2) / u32::from(of.max(1))
}

/// What each weather does to the light and to overworld sight.
pub(super) fn weather_effects(content: &Content) -> String {
    let mut out = String::from(
        "| Weather | Light at a midsummer noon, in the open | In the shade | A full moon's light | \
         Overworld sight lost |\n|---|---:|---:|---:|---:|\n",
    );
    let noon = GameTime::from_calendar(1, 6, 21, 12, 0).expect("a valid date");
    let full_moon = GameTime::from_calendar(1, 1, 16, 0, 0).expect("a valid date");
    let clear = Sun::at(noon, content.sky());
    let open = |sun: &Sun| sun.light.saturating_add(sun.sky).luma();
    let moonlight = |w: Weather| {
        let conditions = Conditions {
            weather: w,
            clouds: Clouds::of(content.climate().def(w)),
        };
        Sky::at(full_moon, content.sky(), conditions)
            .moonlight()
            .luma()
    };
    for w in Weather::ALL {
        let def = content.climate().def(w);
        let clouds = Clouds::of(def);
        let sun = Sun {
            light: clouds.direct(clear.light),
            sky: clouds.sky(clear.sky, clear.light),
            ..clear
        };
        let moon = if content.moons().is_empty() {
            "no moon".to_string()
        } else {
            format!("{}%", share(moonlight(w), moonlight(Weather::Clear)))
        };
        let sight = match def.sight {
            0 => "none".to_string(),
            1 => "1 cell".to_string(),
            n => format!("{n} cells"),
        };
        let _ = writeln!(
            out,
            "| {} | {}% | {}% | {moon} | {sight} |",
            word(w.name(), "Bare"),
            share(open(&sun), open(&clear)),
            share(sun.sky.luma(), clear.sky.luma()),
        );
    }
    let _ = writeln!(
        out,
        "\nPercentages are of the light of a clear sky at the same moment. The shade is where the \
         sun does not reach but the sky does; the brighter it is next to the open ground, the \
         fainter the shadows. The last column is what the weather itself takes from your sight \
         on the overworld; at night its clouds also dim the moon, and with it how far you see \
         by moonlight (see [the overworld](overworld.md))."
    );
    out
}
