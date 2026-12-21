//! Shape light (`assets/data/shape_light.toml`): how much a lit object is lit from its
//! sides, each scene on its own.
//!
//! The client sends these to the console and the free glyphs (`render/free_glyph.rs`,
//! docs/dev/rendering.md "Light"). Presentation only: no
//! rule reads it, so it is not in the content fingerprint.
//!
//! Load-time checks: the lean is finite and above 0, every tilt 0 to 1, a wall face's band 0
//! to 1 and its fall above 0; the highlights' numbers finite and at least 0, their `size` and
//! `full` above 0.

use super::ContentError;
use serde::Deserialize;

/// Shape light's numbers: how readily a side lights its half, and each scene's tilt (0: off).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ShapeLight {
    /// The share of a cell's light by which a side must be brighter (half the difference) to
    /// light its half of the glyph there fully; less lights it less.
    pub lean: f32,
    /// How much more light an object's half takes at most from its brighter side (a far half as
    /// much less): a run's map, its objects, the creatures and the player.
    pub map: f32,
    /// The same for the title scene's painted glyphs.
    pub title: f32,
    /// The same for the death scene's dabs.
    pub death: f32,
    /// The band of a wall's cell, in cells from a face to open space, that the open
    /// neighbour's light lights fully in basic light.
    pub face_band: f32,
    /// The cells past the band over which that light falls off to none (an eased drop); what
    /// falls past the far edge never shows, so a band of 1 lights the whole cell.
    pub face_fall: f32,
    /// The painted highlights' look (`[highlights]`; all 0, none, without it).
    pub highlights: Highlights,
}

/// The painted highlights' numbers (docs/dev/rendering.md "Painted highlights"; the file's
/// header says what each does).
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Highlights {
    pub turn: [f32; 4],
    pub size: [f32; 2],
    pub edge: [f32; 2],
    pub bright: [f32; 2],
    pub next: [f32; 2],
    pub star_from: [f32; 2],
    pub star: [f32; 2],
    pub dome: f32,
    pub lift: f32,
    pub spread: f32,
    pub reach: f32,
    pub bend: f32,
    pub apart: f32,
    pub keep: f32,
    pub gleam: f32,
    pub facet: f32,
    pub fine: f32,
    pub full: f32,
    pub tint: f32,
    pub over: f32,
    pub rise: f32,
}

impl Highlights {
    /// Every number, in the order the renderer's `SheenLook` has them (`light_table.wgsl`),
    /// then two 0s.
    pub fn numbers(&self) -> [f32; 32] {
        let h = self;
        let mut all = [0.0; 32];
        let numbers = [
            &h.turn[..],
            &h.size,
            &h.edge,
            &h.bright,
            &h.next,
            &h.star_from,
            &h.star,
        ];
        let scalars = [
            h.dome, h.lift, h.spread, h.reach, h.bend, h.apart, h.keep, h.gleam, h.facet, h.fine,
            h.full, h.tint, h.over, h.rise,
        ];
        let numbers = numbers.concat().into_iter().chain(scalars);
        all.iter_mut().zip(numbers).for_each(|(to, n)| *to = n);
        all
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    lean: f32,
    #[serde(default)]
    tilt: Tilt,
    #[serde(default)]
    face: Face,
    #[serde(default)]
    highlights: Highlights,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Face {
    band: f32,
    fall: f32,
}

/// Without a `[face]` table: no band, and the fall over the whole cell.
impl Default for Face {
    fn default() -> Self {
        Face {
            band: 0.0,
            fall: 1.0,
        }
    }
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
    let face = file.face;
    if !((0.0..=1.0).contains(&face.band) && face.fall > 0.0) {
        return Err(err("[face] `band` is 0 to 1, `fall` above 0 (cells)".into()));
    }
    let h = file.highlights;
    if h.numbers().iter().any(|n| !(n.is_finite() && *n >= 0.0)) {
        return Err(err("[highlights] numbers are at least 0".into()));
    }
    if h != Highlights::default() && !(h.size.iter().all(|&s| s > 0.0) && h.full > 0.0) {
        return Err(err("[highlights] `size` and `full` are above 0".into()));
    }
    Ok(ShapeLight {
        lean: file.lean,
        map: t.map,
        title: t.title,
        death: t.death,
        face_band: face.band,
        face_fall: face.fall,
        highlights: h,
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
        assert_eq!((shape.face_band, shape.face_fall), (0.0, 1.0));
        let faced = parse("s", &format!("{SHAPE}\n[face]\nband = 0.25\nfall = 0.5\n"));
        let faced = faced.expect("parses");
        assert_eq!((faced.face_band, faced.face_fall), (0.25, 0.5));
        let whole = parse("s", &format!("{SHAPE}\n[face]\nband = 1\nfall = 0.5\n"));
        assert_eq!(
            whole.expect("a face may light the whole cell").face_band,
            1.0
        );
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
            format!("{SHAPE}\n[face]\nband = 0.2\nfall = 0\n"),
            format!("{SHAPE}\n[face]\nband = 1.1\nfall = 0.5\n"),
            format!("{SHAPE}\n[face]\nband = -0.1\nfall = 0.5\n"),
            format!("{SHAPE}\n[face]\nband = 0.5\n"),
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
