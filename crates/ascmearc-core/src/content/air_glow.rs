//! Lights glow in the air (`assets/data/air_glow.toml`, #3420): how thick the air is with smoke,
//! dust, or falling snow on a cell, and what such air takes of the light that falls in it.
//!
//! The client draws it (`crates/ascmearc/src/ui/air_glow.rs`, docs/dev/rendering.md "Air that
//! glows"). Without the file the air holds nothing. Presentation only: no rule reads it, so it is
//! not in the content fingerprint.
//!
//! The same file says what a light shaft takes (`[shaft]`, #3421): the sun's or a moon's light
//! through a window, a doorway, or a gap in a roof into a roofed room
//! (`crates/ascmearc/src/render/shafts.rs`).
//!
//! Load-time checks: every zone kind, weather, and terrain exists and is named once; every
//! density, `most`, `soften`, and the shaft's `light` and `air` is 0 to 1, `full` above 0, a
//! terrain's `reach` at most [`MOST_REACH`], and the shaft's `height` 1 to
//! [`MOST_SHAFT_HEIGHT`].

use super::{Content, ContentError, TerrainId, ZoneKind};
use crate::color::Rgb;
use crate::weather::Weather;
use serde::Deserialize;
use std::collections::BTreeMap;

/// The farthest a terrain's air reaches past its own cell, in cells.
pub const MOST_REACH: u8 = 3;

/// The highest a shaft's opening stands, in cells.
pub const MOST_SHAFT_HEIGHT: u8 = 4;

/// The air's numbers: its colour, how much it takes at most, and what fills it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AirGlow {
    /// The colour the air scatters the light in (the light's own hue tints it).
    pub color: Rgb,
    /// How far a cell of the thickest air (density 1) in full light leans toward [`Self::color`],
    /// 0 to 1.
    pub most: f32,
    /// The point lights' light (the brightest channel, 1 = fully lit) at which a cell's air
    /// glows whole; dimmer light makes it glow less, to none in the dark.
    pub full: f32,
    /// The share of a zone's air a cell in sight beside it takes, 0 to 1: a cloud's edge steps
    /// down instead of ending sharp.
    pub soften: f32,
    /// The density of the air on a zone's cells, by kind (none where absent).
    pub zones: Vec<(ZoneKind, f32)>,
    /// The density of the air under the open sky while a weather falls as snow, by weather.
    pub snow: Vec<(Weather, f32)>,
    /// The air over terrains: their own cells, and `reach` cells past them, thinning.
    pub terrain: Vec<TerrainAir>,
    /// The light shafts: none without `[shaft]`.
    pub shaft: Option<Shaft>,
}

/// A light shaft: the sun's or a moon's light through an opening into a roofed room.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shaft {
    /// The share of the sky's light on the opening that the beam brings in beside it, 0 to 1;
    /// it thins evenly to none past the beam's end.
    pub light: f32,
    /// How high the openings stand, in cells: a beam runs as far as the shadow of a cell this
    /// tall falls.
    pub height: u8,
    /// How far the dust in a beam leans a cell toward [`AirGlow::color`] at the opening in full
    /// light, 0 to 1; less in a dimmer light, and thinning with the beam.
    pub air: f32,
}

/// The air over some terrains (a dusty floor, fire's smoke).
#[derive(Clone, Debug, PartialEq)]
pub struct TerrainAir {
    pub terrain: Vec<TerrainId>,
    /// The air's density on the terrain's own cell, 0 to 1.
    pub density: f32,
    /// How many cells past its own the air reaches, thinning evenly with the distance to none
    /// one cell beyond.
    pub reach: u8,
}

impl AirGlow {
    /// The density of the air on a zone of `kind`'s cells (0 for none).
    pub fn zone(&self, kind: ZoneKind) -> f32 {
        (self.zones.iter())
            .find(|(k, _)| *k == kind)
            .map_or(0.0, |&(_, d)| d)
    }

    /// The density of the air under the open sky while `weather` falls as snow (0 for none).
    pub fn snow(&self, weather: Weather) -> f32 {
        (self.snow.iter())
            .find(|(w, _)| *w == weather)
            .map_or(0.0, |&(_, d)| d)
    }

    /// The air over `terrain`, if any of it is.
    pub fn terrain(&self, terrain: TerrainId) -> Option<&TerrainAir> {
        (self.terrain.iter()).find(|t| t.terrain.contains(&terrain))
    }

    /// The farthest any terrain's air reaches past its cell.
    pub fn reach(&self) -> u8 {
        self.terrain.iter().map(|t| t.reach).max().unwrap_or(0)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    color: Rgb,
    most: f32,
    full: f32,
    #[serde(default)]
    soften: f32,
    #[serde(default)]
    zone: BTreeMap<String, f32>,
    #[serde(default)]
    snow: BTreeMap<String, f32>,
    #[serde(default)]
    terrain: Vec<TerrainRow>,
    shaft: Option<ShaftRow>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ShaftRow {
    light: f32,
    height: u8,
    air: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TerrainRow {
    terrain: Vec<String>,
    density: f32,
    #[serde(default)]
    reach: u8,
}

fn share(what: &str, x: f32) -> Result<f32, String> {
    if (0.0..=1.0).contains(&x) {
        Ok(x)
    } else {
        Err(format!("{what} is 0 to 1"))
    }
}

/// Parses and checks `data/air_glow.toml` against the loaded terrains.
pub(super) fn parse(path: &str, text: &str, content: &Content) -> Result<AirGlow, ContentError> {
    let err = |m: String| ContentError::new(path, m);
    let file: File = toml::from_str(text).map_err(|e| err(e.to_string()))?;
    let most = share("`most`", file.most).map_err(err)?;
    let soften = share("`soften`", file.soften).map_err(err)?;
    if !(file.full.is_finite() && file.full > 0.0) {
        return Err(err("`full` is above 0".into()));
    }
    let mut zones = Vec::new();
    for (name, d) in &file.zone {
        let kind = (ZoneKind::ALL.iter())
            .find(|k| k.id() == name)
            .ok_or_else(|| err(format!("[zone]: no zone kind `{name}`")))?;
        zones.push((*kind, share(&format!("[zone] `{name}`"), *d).map_err(err)?));
    }
    let mut snow = Vec::new();
    for (name, d) in &file.snow {
        let weather =
            Weather::from_id(name).ok_or_else(|| err(format!("[snow]: no weather `{name}`")))?;
        snow.push((
            weather,
            share(&format!("[snow] `{name}`"), *d).map_err(err)?,
        ));
    }
    let mut terrain: Vec<TerrainAir> = Vec::new();
    for row in file.terrain {
        let mut ids = Vec::new();
        for name in &row.terrain {
            let id = (content.terrain_id(name))
                .ok_or_else(|| err(format!("[[terrain]]: unknown terrain `{name}`")))?;
            if ids.contains(&id) || terrain.iter().any(|t| t.terrain.contains(&id)) {
                return Err(err(format!("[[terrain]]: `{name}` is named twice")));
            }
            ids.push(id);
        }
        let density = share("[[terrain]] `density`", row.density).map_err(err)?;
        if row.reach > MOST_REACH {
            return Err(err(format!("[[terrain]]: `reach` is at most {MOST_REACH}")));
        }
        terrain.push(TerrainAir {
            terrain: ids,
            density,
            reach: row.reach,
        });
    }
    let shaft = match file.shaft {
        Some(row) => {
            if !(1..=MOST_SHAFT_HEIGHT).contains(&row.height) {
                return Err(err(format!(
                    "[shaft]: `height` is 1 to {MOST_SHAFT_HEIGHT}"
                )));
            }
            Some(Shaft {
                light: share("[shaft] `light`", row.light).map_err(err)?,
                height: row.height,
                air: share("[shaft] `air`", row.air).map_err(err)?,
            })
        }
        None => None,
    };
    Ok(AirGlow {
        color: file.color,
        most,
        full: file.full,
        soften,
        zones,
        snow,
        terrain,
        shaft,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::builtin as content;

    const AIR: &str = "color = \"#c0c4cc\"\nmost = 0.3\nfull = 0.5\n\n[zone]\nsmoke = 1\n\n\
                       [snow]\nrain = 0.3\nheavy = 0.6\n\n[[terrain]]\nterrain = [\"brazier\"]\n\
                       density = 0.4\nreach = 1\n\n[shaft]\nlight = 0.3\nheight = 2\nair = 0.2\n";

    #[test]
    fn reads_the_air_of_zones_snow_and_terrain() {
        let c = content();
        let air = parse("air_glow.toml", AIR, &c).expect("parses");
        assert_eq!(air.zone(ZoneKind::Smoke), 1.0);
        assert_eq!(air.zone(ZoneKind::Fire), 0.0, "not named: none");
        assert_eq!(air.snow(Weather::HeavyRain), 0.6);
        assert_eq!(air.snow(Weather::Clear), 0.0);
        let brazier = c.terrain_id("brazier").unwrap();
        assert_eq!(air.terrain(brazier).map(|t| t.reach), Some(1));
        assert_eq!(air.reach(), 1);
        let shaft = air.shaft.expect("a shaft");
        assert_eq!((shaft.light, shaft.height, shaft.air), (0.3, 2, 0.2));
        let without = AIR.split("[shaft]").next().unwrap();
        assert_eq!(parse("air_glow.toml", without, &c).unwrap().shaft, None);
    }

    #[test]
    fn refuses_unknown_names_and_bad_numbers() {
        let c = content();
        for bad in [
            AIR.replace("smoke = 1", "steam = 1"),
            AIR.replace("heavy = 0.6", "hail = 0.6"),
            AIR.replace("[\"brazier\"]", "[\"brazier\", \"brazier\"]"),
            AIR.replace("[\"brazier\"]", "[\"lamp_post\"]"),
            AIR.replace("most = 0.3", "most = 1.5"),
            AIR.replace("most = 0.3", "most = 0.3\nsoften = 2"),
            AIR.replace("full = 0.5", "full = 0"),
            AIR.replace("smoke = 1", "smoke = -0.1"),
            AIR.replace("reach = 1", "reach = 9"),
            AIR.replace("reach = 1", "reach = 1\nspread = 2"),
            AIR.replace("light = 0.3", "light = 1.2"),
            AIR.replace("height = 2", "height = 0"),
            AIR.replace("height = 2", "height = 5"),
            AIR.replace("air = 0.2", "air = 2"),
        ] {
            assert!(parse("air_glow.toml", &bad, &c).is_err(), "{bad}");
        }
    }
}
