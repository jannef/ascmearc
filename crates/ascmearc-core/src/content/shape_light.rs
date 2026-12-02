//! Shape light (`assets/data/shape_light.toml`, #2293): how much a lit glyph is lit from one
//! side, each scene on its own.
//!
//! The client sends these to the console and the free glyphs (`render/free_glyph.rs`,
//! docs/dev/rendering.md "Shape light"). Without the file nothing is. Presentation only: no
//! rule reads it, so it is not in the content fingerprint.
//!
//! Load-time checks: the lean is finite and above 0, every tilt 0 to 1.

use super::ContentError;
use serde::Deserialize;

/// Shape light's numbers: how readily the light leans, and each scene's tilt (0: off).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ShapeLight {
    /// The share of a cell's light by which the light on its two sides must differ for a glyph
    /// there to lean fully toward the brighter side; less leans less.
    pub lean: f32,
    /// How much more light the half of a leaning glyph toward the light takes at most, and how
    /// much less its far half: a run's map, its creatures and the player.
    pub map: f32,
    /// The same for the title scene's painted glyphs.
    pub title: f32,
    /// The same for the death scene's paper map and dabs.
    pub death: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    lean: f32,
    #[serde(default)]
    tilt: Tilt,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Tilt {
    #[serde(default)]
    map: f32,
    #[serde(default)]
    title: f32,
    #[serde(default)]
    death: f32,
}

/// Parses and checks `data/shape_light.toml`.
pub(super) fn parse(path: &str, text: &str) -> Result<ShapeLight, ContentError> {
    let err = |m: String| ContentError::new(path, m);
    let file: File = toml::from_str(text).map_err(|e| err(e.to_string()))?;
    if !(file.lean.is_finite() && file.lean > 0.0) {
        return Err(err("`lean` is a share, above 0".into()));
    }
    let t = file.tilt;
    for (scene, tilt) in [("map", t.map), ("title", t.title), ("death", t.death)] {
        if !(0.0..=1.0).contains(&tilt) {
            return Err(err(format!("[tilt] `{scene}` is 0 to 1")));
        }
    }
    Ok(ShapeLight {
        lean: file.lean,
        map: t.map,
        title: t.title,
        death: t.death,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::builtin as content;

    const SHAPE: &str = "lean = 0.2\n\n[tilt]\nmap = 0.3\n";

    #[test]
    fn reads_the_lean_and_each_scene() {
        let shape = parse("shape_light.toml", SHAPE).expect("parses");
        assert_eq!((shape.lean, shape.map), (0.2, 0.3));
        assert_eq!(shape.title, 0.0, "a scene left out is off");
    }

    #[test]
    fn refuses_bad_numbers() {
        for bad in [
            SHAPE.replace("lean = 0.2", "lean = 0"),
            SHAPE.replace("lean = 0.2\n", ""),
            SHAPE.replace("map = 0.3", "map = 1.5"),
            SHAPE.replace("map = 0.3", "map = -0.1"),
            SHAPE.replace("map = 0.3", "map = 0.3\nbevel = 1"),
            SHAPE.replace("lean = 0.2", "lean = 0.2\nbevel = 0.1"),
        ] {
            assert!(parse("shape_light.toml", &bad).is_err(), "{bad}");
        }
    }

    /// The shipped file loads with the built-in content and tilts every scene, visibly but
    /// short of embossed.
    #[test]
    fn the_shipped_file_tilts_every_scene_short_of_embossed() {
        let shape = *content().shape_light();
        for tilt in [shape.map, shape.title, shape.death] {
            assert!(tilt > 0.0 && tilt <= 0.8, "{shape:?}");
        }
    }
}
