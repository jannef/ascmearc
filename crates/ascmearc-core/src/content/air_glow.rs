//! The air on the map (`assets/data/air_glow.toml`): how thick the air is with smoke,
//! gas, or falling snow on a cell, how much such air dims what lies in it, and how much of the
//! light that falls in it it glows with.
//!
//! The client sends what the player perceives of it, the GPU spreads it and draws the fog
//! (`crates/ascmearc/src/ui/air_glow.rs`, docs/dev/rendering.md "The effects, one line each").
//! Presentation only: no rule reads it, so it is not in the content fingerprint.
//!
//! Load-time checks: every zone kind, weather, and terrain exists and is named once; every
//! density is 0 to 1, `dim` and `glow` finite and not below 0, and a terrain's `reach` at most
//! [`MOST_REACH`].

use super::{Content, ContentError, TerrainId, ZoneKind};
use crate::color::Rgb;
use crate::weather::Weather;
use serde::Deserialize;
use std::collections::BTreeMap;

/// The farthest a terrain's air reaches past its own cell, in cells (`solid.wgsl`'s `spread`
/// counts on it).
pub const MOST_REACH: u8 = 3;

/// The air's numbers: its colour, how it dims and glows, and what fills it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AirGlow {
    /// The colour the air scatters the light in (the light's own hue tints it).
    pub color: Rgb,
    /// How much the thickest air (density 1) dims what lies in it: `e^(−dim)` of it shows.
    pub dim: f32,
    /// How much of the point lights' light the thickest air gives back.
    pub glow: f32,
    /// The density of the air on a zone's cells, by kind (none where absent).
    pub zones: Vec<(ZoneKind, f32)>,
    /// The density of the air under the open sky while a weather falls as snow, by weather.
    pub snow: Vec<(Weather, f32)>,
    /// The air over terrains: their own cells, and `reach` cells past them, thinning.
    pub terrain: Vec<TerrainAir>,
}

/// The air over some terrains (a fire's smoke, a brazier's).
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
    dim: f32,
    glow: f32,
    #[serde(default)]
    zone: BTreeMap<String, f32>,
    #[serde(default)]
    snow: BTreeMap<String, f32>,
    #[serde(default)]
    terrain: Vec<TerrainRow>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TerrainRow {
    terrain: Vec<super::Ref<super::TerrainDef>>,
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
    for (name, x) in [("dim", file.dim), ("glow", file.glow)] {
        if !(x.is_finite() && x >= 0.0) {
            return Err(err(format!("`{name}` is a number not below 0")));
        }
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
        for id in row.terrain.iter().map(|t| t.id()) {
            let name = &content.terrain(id).id;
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
    Ok(AirGlow {
        color: file.color,
        dim: file.dim,
        glow: file.glow,
        zones,
        snow,
        terrain,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::builtin as content;

    const AIR: &str = "color = \"#c0c4cc\"\ndim = 0.3\nglow = 0.5\n\n[zone]\nsmoke = 1\n\n\
                       [snow]\nrain = 0.3\nheavy = 0.6\n\n[[terrain]]\nterrain = [\"brazier\"]\n\
                       density = 0.4\nreach = 1\n";

    #[test]
    fn reads_the_air_of_zones_snow_and_terrain() {
        let c = content();
        let air = super::super::table::tests::in_builtin(|| parse("air_glow.toml", AIR, &c))
            .expect("parses");
        assert_eq!(air.zone(ZoneKind::Smoke), 1.0);
        assert_eq!(air.zone(ZoneKind::Fire), 0.0, "not named: none");
        assert_eq!(air.snow(Weather::HeavyRain), 0.6);
        assert_eq!(air.snow(Weather::Clear), 0.0);
        let brazier = c.terrain_id("brazier").unwrap();
        assert_eq!(air.terrain(brazier).map(|t| t.reach), Some(1));
        assert_eq!(air.reach(), 1);
    }

    #[test]
    fn refuses_unknown_names_and_bad_numbers() {
        let c = content();
        for bad in [
            AIR.replace("smoke = 1", "steam = 1"),
            AIR.replace("heavy = 0.6", "hail = 0.6"),
            AIR.replace("[\"brazier\"]", "[\"brazier\", \"brazier\"]"),
            AIR.replace("[\"brazier\"]", "[\"lamp_post\"]"),
            AIR.replace("dim = 0.3", "dim = -1"),
            AIR.replace("glow = 0.5", "glow = -0.5"),
            AIR.replace("smoke = 1", "smoke = -0.1"),
            AIR.replace("reach = 1", "reach = 9"),
            AIR.replace("reach = 1", "reach = 1\nspread = 2"),
        ] {
            let read = super::super::table::tests::in_builtin(|| parse("air_glow.toml", &bad, &c));
            assert!(read.is_err(), "{bad}");
        }
    }
}
