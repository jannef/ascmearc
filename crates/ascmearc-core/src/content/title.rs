//! The title scene (`assets/data/title.toml`): the land drawn behind the main menu.
//!
//! The client composes it for whatever size its window is
//! (`crates/ascmearc/src/ui/title_scene.rs`, docs/dev/rendering.md "The title scene"): the land
//! from folds of noise sorted into terrain by the `[[ground]]` rules, the `[[course]]`s of
//! rivers and roads drawn through it, hand-made `[[feature]]`s laid over it at a share of the
//! window, `[[light]]`s over the night's own, and particle kinds
//! on a `[[field]]` of cells or at an `[[emitter]]`. Without the file there is no scene: the
//! menu stands on black. Presentation only: no rule reads it, so it is not in the content
//! fingerprint.
//!
//! Load-time checks: every terrain and particle kind exists, a kind placed here is a continuous
//! one (a `rate`), the last ground rule takes every cell, a feature's rows are as wide as each
//! other and every character of them is in its legend, and every number is in its range.
//! Nothing is clamped when it is drawn.

use super::{Content, ContentError, ParticleKindId, TerrainId};
use crate::color::Rgb;
use serde::Deserialize;
use std::collections::BTreeMap;

/// The scene behind the main menu.
#[derive(Clone, Debug, PartialEq)]
pub struct TitleScene {
    /// What the land's noise is drawn from: another number, another land.
    pub seed: u64,
    /// The size of the land's folds, in cell heights.
    pub grain: f32,
    /// The night's own light on every cell (1 is fully lit, as a light's colour).
    pub ambient: Rgb,
    /// How much of its colours the land keeps under that light alone (0 grey, to 1): a
    /// `[[light]]` shows them whole.
    pub saturation: f32,
    /// How much of the light is kept right behind the menu's window, and the reach of that
    /// dimming either way of the window's middle, in cells.
    pub calm: Option<Calm>,
    pub clouds: Option<Clouds>,
    /// What a cell's two numbers make it: the first rule that fits.
    pub ground: Vec<Ground>,
    pub rises: Vec<Rise>,
    pub courses: Vec<Course>,
    pub features: Vec<Feature>,
    pub lights: Vec<TitleLight>,
    pub fields: Vec<Field>,
    pub emitters: Vec<Emitter>,
}

/// The dimming behind the menu's window.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Calm {
    /// The share of the light kept at the window's middle (0 to 1).
    pub keep: f32,
    /// Columns and rows from the middle at which nothing is dimmed any more.
    pub reach: [f32; 2],
}

/// Cloud shadows drifting over the land: they dim the night's own light, never a `[[light]]`.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Clouds {
    /// The share of the night's light the thickest cloud takes (0 to 1).
    pub shade: f32,
    /// A cloud's size, in cell heights.
    pub size: f32,
    /// Their drift, in cell heights a second, `[x, y]`.
    pub wind: [f32; 2],
}

/// One rule of the ground: the terrain of a cell whose numbers are all within its ranges.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ground {
    pub terrain: TerrainId,
    /// How high the land lies (0 to 1).
    pub elevation: [f32; 2],
    /// How wooded it is (0 to 1).
    pub wood: [f32; 2],
}

/// The land raised (or, negative, sunk) about a point of the window.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rise {
    /// Where, as shares of the window's width and height.
    pub at: [f32; 2],
    /// How far it reaches across and down, in cell heights: the land keeps its size whatever
    /// the window's.
    pub reach: [f32; 2],
    /// How much it adds to the elevation at its middle (-1 to 1).
    pub by: f32,
}

/// A river or a road: a line of one terrain through places of the window, wandering between
/// them as the land's folds turn it.
#[derive(Clone, Debug, PartialEq)]
pub struct Course {
    pub terrain: TerrainId,
    /// The places it runs through, in order, as shares of the window: two at least.
    pub through: Vec<[f32; 2]>,
    /// How wide it is, in cell heights (0.5 to 16).
    pub width: f32,
    /// How far it strays from the straight line, in cell heights (0 to 32).
    pub wander: f32,
}

/// A hand-made piece of the map, its middle at a share of the window.
#[derive(Clone, Debug, PartialEq)]
pub struct Feature {
    pub at: [f32; 2],
    /// Row-major, `width` a row; `None` leaves the ground as it is.
    pub cells: Vec<Option<TerrainId>>,
    pub width: usize,
}

/// A light over the land.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TitleLight {
    /// Where, as shares of the window's width and height.
    pub at: [f32; 2],
    pub color: Rgb,
    /// Its light at its middle, in the colour's own measure (above 0, at most 8).
    pub strength: f32,
    /// How far it reaches, as a share of the window's width (above 0, at most 2).
    pub reach: f32,
    /// At least this many cell heights, however small the window (0 to 200).
    #[serde(default)]
    pub least: f32,
    /// How much of its colour it lays on the backgrounds of the cells at its middle, less
    /// farther out (0 to 1): the smoke and the air it lights, where the land's own dark
    /// backgrounds would show none of it.
    #[serde(default)]
    pub wash: f32,
    /// A slow swell of its strength: none when left out, and with the `flicker` effect off.
    pub breathe: Option<Breathe>,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Breathe {
    /// Seconds a swell (1 to 120).
    pub period: f32,
    /// The share of the strength it adds and takes (0 to 0.5).
    pub amount: f32,
}

/// A particle kind emitted on every cell of the scene, or only on those of some terrains.
#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub kind: ParticleKindId,
    /// Sorted; empty for every cell.
    pub terrain: Vec<TerrainId>,
    /// The share of the cells that emit (above 0, at most 1).
    pub density: f32,
}

/// A particle kind emitted at a point of the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Emitter {
    pub kind: ParticleKindId,
    pub at: [f32; 2],
    /// From there, in cells.
    pub offset: [f32; 2],
    /// How many emitters of it stand there, each on its own beat (1 to 8).
    pub copies: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    seed: u64,
    grain: f32,
    ambient: Rgb,
    saturation: f32,
    calm: Option<Calm>,
    clouds: Option<Clouds>,
    ground: Vec<GroundRow>,
    #[serde(default)]
    rise: Vec<Rise>,
    #[serde(default)]
    course: Vec<CourseRow>,
    #[serde(default)]
    feature: Vec<FeatureRow>,
    #[serde(default)]
    light: Vec<TitleLight>,
    #[serde(default)]
    field: Vec<FieldRow>,
    #[serde(default)]
    emitter: Vec<EmitterRow>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GroundRow {
    terrain: String,
    elevation: Option<[f32; 2]>,
    wood: Option<[f32; 2]>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CourseRow {
    terrain: String,
    through: Vec<[f32; 2]>,
    width: f32,
    #[serde(default)]
    wander: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FeatureRow {
    at: [f32; 2],
    rows: Vec<String>,
    /// A character of the rows to its terrain; a space leaves the ground.
    legend: BTreeMap<char, String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FieldRow {
    kind: String,
    #[serde(default)]
    terrain: Vec<String>,
    density: Option<f32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EmitterRow {
    kind: String,
    at: [f32; 2],
    #[serde(default)]
    offset: [f32; 2],
    copies: Option<u32>,
}

/// Parses and checks `data/title.toml` against the loaded terrain and particle kinds.
pub(super) fn parse(path: &str, text: &str, content: &Content) -> Result<TitleScene, ContentError> {
    let err = |m: String| ContentError::new(path, m);
    let file: File = toml::from_str(text).map_err(|e| err(e.to_string()))?;
    let within = |what: &str, v: f32, min: f32, max: f32| {
        if v.is_finite() && (min..=max).contains(&v) {
            Ok(())
        } else {
            Err(err(format!("{what} is {v}: it must be {min} to {max}")))
        }
    };
    let share =
        |what: &str, at: [f32; 2]| within(what, at[0], 0.0, 1.0).and(within(what, at[1], 0.0, 1.0));
    let terrain = |name: &str| {
        (content.terrain_id(name)).ok_or_else(|| err(format!("unknown terrain `{name}`")))
    };
    // A kind placed here runs for as long as the menu stands.
    let kind = |name: &str| {
        let id = (content.particles().kind_id(name))
            .ok_or_else(|| err(format!("unknown particle kind `{name}`")))?;
        if content.particles().kind(id).rate <= 0.0 {
            return Err(err(format!(
                "particle kind `{name}` is a burst: the scene takes a kind with a `rate`"
            )));
        }
        Ok(id)
    };

    within("grain", file.grain, 2.0, 200.0)?;
    within("saturation", file.saturation, 0.0, 1.0)?;
    if let Some(calm) = file.calm {
        within("calm.keep", calm.keep, 0.0, 1.0)?;
        within("calm.reach", calm.reach[0], 1.0, 400.0)?;
        within("calm.reach", calm.reach[1], 1.0, 400.0)?;
    }
    if let Some(clouds) = file.clouds {
        within("clouds.shade", clouds.shade, 0.0, 1.0)?;
        within("clouds.size", clouds.size, 2.0, 400.0)?;
        within("clouds.wind", clouds.wind[0], -8.0, 8.0)?;
        within("clouds.wind", clouds.wind[1], -8.0, 8.0)?;
    }

    let mut ground = Vec::new();
    for row in &file.ground {
        let range = |what: &str, r: Option<[f32; 2]>| {
            let [min, max] = r.unwrap_or([0.0, 1.0]);
            let what = format!("ground `{}`: {what}", row.terrain);
            within(&what, min, 0.0, 1.0)?;
            within(&what, max, min, 1.0)?;
            Ok([min, max])
        };
        ground.push(Ground {
            terrain: terrain(&row.terrain)?,
            elevation: range("elevation", row.elevation)?,
            wood: range("wood", row.wood)?,
        });
    }
    let whole = [0.0, 1.0];
    if !(ground.last()).is_some_and(|g| (g.elevation, g.wood) == (whole, whole)) {
        return Err(err(
            "the last `[[ground]]` must have no range, so that every cell has a terrain"
                .to_string(),
        ));
    }

    for rise in &file.rise {
        share("rise.at", rise.at)?;
        within("rise.reach", rise.reach[0], 0.5, 400.0)?;
        within("rise.reach", rise.reach[1], 0.5, 400.0)?;
        within("rise.by", rise.by, -1.0, 1.0)?;
    }

    let mut courses = Vec::new();
    for row in &file.course {
        if row.through.len() < 2 || row.through.len() > 32 {
            return Err(err(format!(
                "course `{}`: `through` names 2 to 32 places",
                row.terrain
            )));
        }
        for &at in &row.through {
            share("course.through", at)?;
        }
        within("course.width", row.width, 0.5, 16.0)?;
        within("course.wander", row.wander, 0.0, 32.0)?;
        courses.push(Course {
            terrain: terrain(&row.terrain)?,
            through: row.through.clone(),
            width: row.width,
            wander: row.wander,
        });
    }

    let mut features = Vec::new();
    for row in &file.feature {
        share("feature.at", row.at)?;
        let width = row.rows.first().map_or(0, |r| r.chars().count());
        if width == 0 || width > 64 || row.rows.len() > 64 {
            return Err(err(
                "a feature has 1 to 64 rows of 1 to 64 characters".to_string()
            ));
        }
        let mut cells = Vec::new();
        for line in &row.rows {
            if line.chars().count() != width {
                return Err(err(format!(
                    "a feature's rows differ in width: `{line}` is not {width} wide"
                )));
            }
            for ch in line.chars() {
                cells.push(match (ch, row.legend.get(&ch)) {
                    (_, Some(name)) => Some(terrain(name)?),
                    (' ', None) => None,
                    _ => return Err(err(format!("a feature's legend has no `{ch}`"))),
                });
            }
        }
        features.push(Feature {
            at: row.at,
            cells,
            width,
        });
    }

    for light in &file.light {
        share("light.at", light.at)?;
        within("light.strength", light.strength, 0.001, 8.0)?;
        within("light.reach", light.reach, 0.001, 2.0)?;
        within("light.least", light.least, 0.0, 200.0)?;
        within("light.wash", light.wash, 0.0, 1.0)?;
        if let Some(breathe) = light.breathe {
            within("light.breathe.period", breathe.period, 1.0, 120.0)?;
            within("light.breathe.amount", breathe.amount, 0.0, 0.5)?;
        }
    }

    let mut fields = Vec::new();
    for row in &file.field {
        let density = row.density.unwrap_or(1.0);
        within("field.density", density, 0.001, 1.0)?;
        let mut on = (row.terrain.iter())
            .map(|t| terrain(t))
            .collect::<Result<Vec<_>, _>>()?;
        on.sort();
        on.dedup();
        fields.push(Field {
            kind: kind(&row.kind)?,
            terrain: on,
            density,
        });
    }

    let mut emitters = Vec::new();
    for row in &file.emitter {
        share("emitter.at", row.at)?;
        within("emitter.offset", row.offset[0], -64.0, 64.0)?;
        within("emitter.offset", row.offset[1], -64.0, 64.0)?;
        let copies = row.copies.unwrap_or(1);
        if !(1..=8).contains(&copies) {
            return Err(err(format!(
                "emitter.copies is {copies}: it must be 1 to 8"
            )));
        }
        emitters.push(Emitter {
            kind: kind(&row.kind)?,
            at: row.at,
            offset: row.offset,
            copies,
        });
    }

    Ok(TitleScene {
        seed: file.seed,
        grain: file.grain,
        ambient: file.ambient,
        saturation: file.saturation,
        calm: file.calm,
        clouds: file.clouds,
        ground,
        rises: file.rise,
        courses,
        features,
        lights: file.light,
        fields,
        emitters,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::ContentFiles;

    const PATH: &str = "data/title.toml";

    fn load_with(text: &str) -> Result<Content, ContentError> {
        let mut files = ContentFiles::builtin();
        files.insert(PATH, text);
        Content::load(&files)
    }

    fn shipped() -> String {
        ContentFiles::builtin().get(PATH).unwrap().to_string()
    }

    #[test]
    fn the_shipped_scene_loads_and_fills_every_cell() {
        let content = Content::builtin().unwrap();
        let scene = content.title().expect("the scene");
        assert!(!scene.features.is_empty() && !scene.lights.is_empty());
        assert!(scene.fields.len() + scene.emitters.len() > 0);
        let last = scene.ground.last().unwrap();
        assert_eq!(last.elevation, [0.0, 1.0]);
    }

    #[test]
    fn without_the_file_there_is_no_scene() {
        let mut files = ContentFiles::builtin();
        files.remove(PATH);
        assert!(Content::load(&files).unwrap().title().is_none());
    }

    #[test]
    fn bad_files_are_refused() {
        let shipped = shipped();
        let cases = [
            (
                shipped.replace("terrain = \"mountains\"", "terrain = \"mountainz\""),
                "unknown terrain `mountainz`",
            ),
            (
                shipped.replace("kind = \"title_ash\"", "kind = \"title_ashes\""),
                "unknown particle kind `title_ashes`",
            ),
            (
                shipped.replace("kind = \"title_ash\"", "kind = \"door_dust\""),
                "is a burst",
            ),
            (
                format!("{shipped}\n[[ground]]\nterrain = \"plains\"\nwood = [0.5, 1.0]\n"),
                "the last `[[ground]]` must have no range",
            ),
            (
                format!(
                    "{shipped}\n[[course]]\nterrain = \"river\"\nthrough = [[0.5, 0.5]]\nwidth = 1.0\n"
                ),
                "`through` names 2 to 32 places",
            ),
            (
                format!(
                    "{shipped}\n[[light]]\nat = [0.5, 1.5]\ncolor = \"#ffffff\"\nstrength = 1.0\nreach = 0.2\n"
                ),
                "light.at is 1.5",
            ),
            (
                format!(
                    "{shipped}\n[[feature]]\nat = [0.5, 0.5]\nrows = [\"ab\", \"a\"]\nlegend = {{ a = \"plains\", b = \"hills\" }}\n"
                ),
                "rows differ in width",
            ),
            (
                format!(
                    "{shipped}\n[[feature]]\nat = [0.5, 0.5]\nrows = [\"ab\"]\nlegend = {{ a = \"plains\" }}\n"
                ),
                "legend has no `b`",
            ),
        ];
        for (text, why) in cases {
            let err = load_with(&text).unwrap_err();
            assert!(err.message.contains(why), "{why}: {}", err.message);
        }
    }

    #[test]
    fn the_scene_is_not_in_the_fingerprint() {
        let a = Content::builtin().unwrap().fingerprint_for("showcase");
        let text = shipped().replace("seed = ", "seed = 1");
        assert_ne!(text, shipped());
        assert_eq!(a, load_with(&text).unwrap().fingerprint_for("showcase"));
    }
}
