//! Shape light (`assets/data/shape_light.toml`, #2293): how much a lit glyph's ink is lit by
//! its shape, each scene on its own.
//!
//! The client sends these to the console and the free glyphs (`render/free_glyph.rs`,
//! docs/dev/rendering.md "Shape light"). Without the file nothing is. Presentation only: no
//! rule reads it, so it is not in the content fingerprint.
//!
//! Load-time checks: every number is finite, the strengths, rims, and tilt 0 to 1, the bevel
//! above 0.

use super::ContentError;
use serde::Deserialize;

/// Shape light's numbers: the bevel's width, how readily the light leans, and each scene's
/// strength.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ShapeLight {
    /// The bevel's width inside the ink's edge, in cell widths.
    pub bevel: f32,
    /// The share of a cell's light by which the light on its two sides must differ for a glyph
    /// there to lean fully toward the brighter side; less leans less.
    pub lean: f32,
    /// How much more light the side of a leaning glyph toward the light takes at most across the
    /// whole glyph, and how much less its far side (a scene with shape light on).
    pub tilt: f32,
    /// A run's map, its creatures and the player.
    pub map: ShapeStrength,
    /// The title scene's painted glyphs.
    pub title: ShapeStrength,
    /// The death scene's paper map and dabs.
    pub death: ShapeStrength,
}

/// How strongly a scene's glyphs are lit by their shape; both 0: not at all.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShapeStrength {
    /// How much more light a stroke's side facing the light takes at most, and how much less
    /// its far side.
    pub strength: f32,
    /// How much more again its lit edge takes at most.
    pub rim: f32,
}

impl ShapeStrength {
    /// Whether it lights anything.
    pub fn is_on(&self) -> bool {
        self.strength > 0.0 || self.rim > 0.0
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    bevel: f32,
    lean: f32,
    tilt: f32,
    #[serde(default)]
    map: ShapeStrength,
    #[serde(default)]
    title: ShapeStrength,
    #[serde(default)]
    death: ShapeStrength,
}

/// Parses and checks `data/shape_light.toml`.
pub(super) fn parse(path: &str, text: &str) -> Result<ShapeLight, ContentError> {
    let err = |m: String| ContentError::new(path, m);
    let file: File = toml::from_str(text).map_err(|e| err(e.to_string()))?;
    if !(file.bevel.is_finite() && file.bevel > 0.0) {
        return Err(err("`bevel` is cell widths, above 0".into()));
    }
    if !(file.lean.is_finite() && file.lean > 0.0) {
        return Err(err("`lean` is a share, above 0".into()));
    }
    if !(0.0..=1.0).contains(&file.tilt) {
        return Err(err("`tilt` is 0 to 1".into()));
    }
    let scenes = [
        ("map", file.map),
        ("title", file.title),
        ("death", file.death),
    ];
    for (table, s) in scenes {
        if ![s.strength, s.rim].iter().all(|v| (0.0..=1.0).contains(v)) {
            return Err(err(format!("[{table}]: `strength` and `rim` are 0 to 1")));
        }
    }
    Ok(ShapeLight {
        bevel: file.bevel,
        lean: file.lean,
        tilt: file.tilt,
        map: file.map,
        title: file.title,
        death: file.death,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::builtin as content;

    const SHAPE: &str =
        "bevel = 0.1\nlean = 0.2\ntilt = 0.3\n\n[map]\nstrength = 0.1\nrim = 0.05\n";

    #[test]
    fn reads_the_bevel_and_each_scene() {
        let shape = parse("shape_light.toml", SHAPE).expect("parses");
        assert_eq!((shape.bevel, shape.lean, shape.tilt), (0.1, 0.2, 0.3));
        assert_eq!((shape.map.strength, shape.map.rim), (0.1, 0.05));
        assert!(shape.map.is_on());
        assert!(!shape.title.is_on(), "a scene left out is off");
    }

    #[test]
    fn refuses_bad_numbers() {
        for bad in [
            SHAPE.replace("bevel = 0.1", "bevel = 0"),
            SHAPE.replace("bevel = 0.1\n", ""),
            SHAPE.replace("lean = 0.2", "lean = 0"),
            SHAPE.replace("tilt = 0.3", "tilt = 1.5"),
            SHAPE.replace("strength = 0.1", "strength = -0.1"),
            SHAPE.replace("rim = 0.05", "rim = 2"),
            SHAPE.replace("rim = 0.05", "rim = 0.05\nglow = 1"),
        ] {
            assert!(parse("shape_light.toml", &bad).is_err(), "{bad}");
        }
    }

    /// The shipped file loads with the built-in content and lights every scene, visibly but
    /// short of embossed.
    #[test]
    fn the_shipped_file_lights_every_scene_short_of_embossed() {
        let shape = *content().shape_light();
        assert!(shape.tilt > 0.0 && shape.tilt <= 0.8, "{shape:?}");
        for s in [shape.map, shape.title, shape.death] {
            assert!(s.is_on() && s.strength <= 0.6 && s.rim <= 0.35, "{s:?}");
        }
    }
}
