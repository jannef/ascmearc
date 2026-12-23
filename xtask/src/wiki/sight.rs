//! Sight on the overworld: by daylight, twilight, moonlight, and weather.

use super::util::word;
use ascmearc_simulation::content::{Content, LightId};
use ascmearc_simulation::daylight::{
    MOONLIGHT_PER_CELL, SIGHT_DAY, SIGHT_MOONLIT, SIGHT_NIGHT, overworld_sight,
};
use ascmearc_simulation::light::{Light, Moon, Sky, Sun};
use ascmearc_simulation::perception::VIEW_RADIUS;
use ascmearc_simulation::time::GameTime;
use ascmearc_simulation::weather::{Clouds, Conditions, Weather};
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[
    ("overworld-sight.md", overworld_sight_table),
    ("light-beacons.md", light_beacons),
];

/// What a light its bearer gives off takes off their passive against a watcher's noticing check
/// (`data/lights.toml` `beacon`, `data/surprise.toml` `[notice] beacon` for the rest), the least
/// first.
pub(super) fn light_beacons(content: &Content) -> String {
    let Some(rules) = content.surprise().notice else {
        return "Nobody hides from anyone, light or no light.\n".into();
    };
    // Named as the player knows them (`vision.rs`): by what gives the light.
    let mut beacons: Vec<(i32, String)> = (content.light_presets().iter().enumerate())
        .filter_map(|(i, l)| {
            let id = LightId(i as u16);
            let name = (super::vision::your_light(content, id))
                .unwrap_or_else(|| super::vision::light_name(content, id));
            l.beacon.map(|b| (b, name))
        })
        .collect();
    beacons.sort();
    let mut out = String::from("| Light you give off | Off your passive |\n|---|:---:|\n");
    for (beacon, name) in beacons {
        let _ = writeln!(out, "| {name} | \u{2212}{beacon} |");
    }
    let _ = writeln!(
        out,
        "| any other: a spell's glow, glowing gear, burning, Inner light | \u{2212}{} |",
        rules.beacon
    );
    out
}

/// A share of full light (255) in whole percent, rounded.
pub(super) fn percent_of_full(luma: u16) -> u32 {
    (u32::from(luma) * 100 + 127) / 255
}

/// The light of the brightest moon when full and high, if there are moons.
fn brightest_moon(content: &Content) -> Option<Light> {
    content
        .moons()
        .iter()
        .map(Moon::brightest)
        .max_by_key(|l| l.luma())
}

pub(super) fn overworld_sight_table(content: &Content) -> String {
    let mut out = String::from("| When | Sight on the overworld |\n|---|---:|\n");
    let _ = writeln!(
        out,
        "| Day: the sun is above the horizon | {SIGHT_DAY} cells |"
    );
    let _ = writeln!(
        out,
        "| Dusk and dawn: the sun from the horizon down to 6° below it | {} cells, one less for \
         each degree lower, down to {} |",
        SIGHT_DAY - 1,
        SIGHT_NIGHT + 1
    );
    let _ = writeln!(out, "| Night, no moonlight | {SIGHT_NIGHT} cells |");
    let midnight = GameTime::from_calendar(1, 1, 1, 0, 0).expect("a valid date");
    if let Some(full) = brightest_moon(content) {
        let half = Light::new(full.rgb[0] / 2, full.rgb[1] / 2, full.rgb[2] / 2, 0);
        for (name, light) in [("half", half), ("full", full)] {
            let sight = overworld_sight(&Sun::at(midnight, content.sky()), light, 0);
            let _ = writeln!(
                out,
                "| Night, a {name} moon high in the sky | {sight} cells |"
            );
        }
    }
    // Clouds dim the moon, so they shorten moonlit sight even when they take no cells away.
    if !content.moons().is_empty() {
        let full_moon = GameTime::from_calendar(1, 1, 16, 0, 0).expect("a valid date");
        for weather in [Weather::Overcast, Weather::Rain, Weather::HeavyRain] {
            let def = content.climate().def(weather);
            let conditions = Conditions {
                weather,
                clouds: Clouds::of(def),
            };
            let sky = Sky::at(full_moon, content.sky(), conditions);
            let sight = overworld_sight(&sky.sun, sky.moonlight(), def.sight);
            let under = match weather {
                Weather::Overcast => "overcast".to_string(),
                w => format!("in {}", word(w.name(), "bare")),
            };
            let _ = writeln!(
                out,
                "| Night, a full moon high in the sky, {under} | {sight} cells |"
            );
        }
    }
    let noon = GameTime::from_calendar(1, 1, 1, 12, 0).expect("a valid date");
    for weather in [Weather::Rain, Weather::HeavyRain] {
        let lost = content.climate().def(weather).sight;
        if lost > 0 {
            let sight = overworld_sight(&Sun::at(noon, content.sky()), Light::DARK, lost);
            let name = word(weather.name(), "bare");
            let _ = writeln!(out, "| Day, in {name} | {sight} cells |");
        }
    }
    let _ = writeln!(
        out,
        "\nAt night moonlight (all moons together) adds a cell of sight for every {}% of full light \
         it gives, but by moonlight you never see farther than {SIGHT_MOONLIT} cells. Clouds dim \
         the moon, and rain takes cells away at any hour (see [the weather](weather.md)), but you \
         always see at least {SIGHT_NIGHT}. The farthest you can ever see is {VIEW_RADIUS} cells.",
        percent_of_full(MOONLIGHT_PER_CELL)
    );
    out
}
