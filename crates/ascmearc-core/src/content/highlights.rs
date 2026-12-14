//! Painted highlights (`assets/data/highlights.toml`, #3419): how a shiny thing's `shine` (its
//! material's, its terrain's, its creature type's) becomes the few bright spots the client
//! paints on its glyph's ink, the way a miniature painter paints non-metallic metal.
//!
//! The client finds and draws the spots (`render/highlights.rs`, `ui/highlights.rs`;
//! docs/dev/rendering.md "Painted highlights"). Without the file there are none. Presentation
//! only: no rule reads it, so it is not in the content fingerprint.
//!
//! Load-time checks: every number finite; `least` 0 to 1; the exponents at least 1, the matte
//! one at most the polished one; sizes above 0, the polished one at most the matte one; `most`
//! 1 to [`MOST_SPOTS`]; shares 0 to 1.

use super::ContentError;
use serde::Deserialize;

/// The most spots a glyph may take (`most`).
pub const MOST_SPOTS: u8 = 4;

/// The numbers of the painted highlights. `s` below is a thing's shine, 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Highlights {
    /// Below this shine a thing has no highlights (cloth, fur, earth): 0 with no file.
    pub least: f32,
    /// The specular exponent at shine `least` and at 1 (Blinn-Phong's `n`): between them it
    /// goes geometrically, `matte · (polished / matte)^t` with `t` the shine's way from `least`
    /// to 1. A larger exponent is a sharper highlight.
    pub exponent: (f32, f32),
    /// A spot's diameter at shine `least`, in cell heights: at an exponent `n` it is this times
    /// √(matte / n), a lobe's width going as 1/√n.
    pub size: f32,
    /// The smallest a spot is drawn, in cell heights, so it reads at the cell's scale.
    pub smallest: f32,
    /// How bright a spot is over its lit cell at shine `least` and at 1 (1 is the light
    /// itself): linear between.
    pub bright: (f32, f32),
    /// How many spots a glyph takes at most at shine 1 (one at `least`, rounded between).
    pub most: u8,
    /// A spot past the first is taken only if its highlight is at least this share of the first's.
    pub keep: f32,
    /// How far apart a glyph's spots are at least, in cell heights.
    pub apart: f32,
    /// How much of the thing's own colour a spot takes (the rest white).
    pub tint: f32,
    /// At or above this shine a spot glows (bloom) by `bloom`, and has a faint halo `halo` times
    /// its diameter at `halo_alpha` round it (a glint, which reads even on pale ink).
    pub bloom_from: f32,
    pub bloom: f32,
    pub halo: f32,
    pub halo_alpha: f32,
    /// The glyph's strokes as a relief: how far the ink is blurred into a height (in cell
    /// heights) and how steep its sides are at most, in degrees.
    pub round: f32,
    pub steepest: f32,
    /// How high a point light stands over the floor, in cells: how steeply it falls on a glyph
    /// that many cells away.
    pub light_height: f32,
    /// A cell darker than this (its brightest channel, 1 fully lit) has no highlights.
    pub least_light: f32,
    /// The most spots in a frame; past them the rest are left out (the nearest first).
    pub budget: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    least: f32,
    exponent: Pair,
    size: f32,
    smallest: f32,
    bright: Pair,
    most: u8,
    keep: f32,
    apart: f32,
    tint: f32,
    bloom_from: f32,
    bloom: f32,
    halo: f32,
    halo_alpha: f32,
    round: f32,
    steepest: f32,
    light_height: f32,
    least_light: f32,
    budget: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Pair {
    matte: f32,
    polished: f32,
}

/// Parses and checks `data/highlights.toml`.
pub(super) fn parse(path: &str, text: &str) -> Result<Highlights, ContentError> {
    let err = |m: &str| ContentError::new(path, m.to_string());
    let f: File = toml::from_str(text).map_err(|e| ContentError::new(path, e.to_string()))?;
    let numbers = [
        f.least,
        f.exponent.matte,
        f.exponent.polished,
        f.size,
        f.smallest,
        f.bright.matte,
        f.bright.polished,
        f.keep,
        f.apart,
        f.tint,
        f.bloom_from,
        f.bloom,
        f.halo,
        f.halo_alpha,
        f.round,
        f.steepest,
        f.light_height,
        f.least_light,
    ];
    if numbers.iter().any(|n| !n.is_finite() || *n < 0.0) {
        return Err(err("every number is finite and at least 0"));
    }
    let share = |n: f32| (0.0..=1.0).contains(&n);
    if !(share(f.least)
        && share(f.keep)
        && share(f.tint)
        && share(f.bloom_from)
        && share(f.halo_alpha))
    {
        return Err(err(
            "`least`, `keep`, `tint`, `bloom_from`, and `halo_alpha` are 0 to 1",
        ));
    }
    if !(f.exponent.matte >= 1.0 && f.exponent.matte <= f.exponent.polished) {
        return Err(err(
            "[exponent] `matte` is at least 1 and at most `polished`",
        ));
    }
    if !(f.size > 0.0 && f.round > 0.0 && f.light_height > 0.0) {
        return Err(err("`size`, `round`, and `light_height` are above 0"));
    }
    if !(1..=MOST_SPOTS).contains(&f.most) {
        return Err(err(&format!("`most` is 1 to {MOST_SPOTS}")));
    }
    if f.steepest >= 90.0 {
        return Err(err("`steepest` is below 90"));
    }
    Ok(Highlights {
        least: f.least,
        exponent: (f.exponent.matte, f.exponent.polished),
        size: f.size,
        smallest: f.smallest,
        bright: (f.bright.matte, f.bright.polished),
        most: f.most,
        keep: f.keep,
        apart: f.apart,
        tint: f.tint,
        bloom_from: f.bloom_from,
        bloom: f.bloom,
        halo: f.halo,
        halo_alpha: f.halo_alpha,
        round: f.round,
        steepest: f.steepest,
        light_height: f.light_height,
        least_light: f.least_light,
        budget: f.budget,
    })
}

/// How shine `s` paints: the exponent, the spot's diameter (cell heights), its brightness, and
/// how many spots at most; `None` below `least` (matte: none).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paint {
    pub exponent: f32,
    pub size: f32,
    pub bright: f32,
    pub count: u8,
}

impl Highlights {
    /// How a thing of shine `s` is painted ([`Paint`]), if at all.
    pub fn paint(&self, s: f32) -> Option<Paint> {
        if self.most == 0 || s < self.least || s <= 0.0 {
            return None;
        }
        let t = if self.least >= 1.0 {
            1.0
        } else {
            ((s - self.least) / (1.0 - self.least)).clamp(0.0, 1.0)
        };
        let (matte, polished) = self.exponent;
        let exponent = matte * (polished / matte).powf(t);
        Some(Paint {
            exponent,
            size: self.size * (matte / exponent).sqrt(),
            bright: self.bright.0 + (self.bright.1 - self.bright.0) * t,
            count: 1 + (f32::from(self.most - 1) * t).round() as u8,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "least = 0.2\nsize = 0.2\nsmallest = 0.07\nmost = 3\nkeep = 0.5\n\
        apart = 0.25\ntint = 0.3\nbloom_from = 0.7\nbloom = 0.3\nhalo = 2.5\nhalo_alpha = 0.3\nround = 0.04\nsteepest = 60\n\
        light_height = 1\nleast_light = 0.1\nbudget = 100\n\
        [exponent]\nmatte = 8\npolished = 128\n[bright]\nmatte = 0.3\npolished = 1.5\n";

    #[test]
    fn a_shinier_thing_paints_smaller_brighter_sharper_and_more_spots() {
        let h = parse("highlights.toml", FILE).expect("parses");
        assert_eq!(h.paint(0.1), None, "below `least`: matte, none");
        let matte = h.paint(0.2).expect("at least");
        let polished = h.paint(1.0).expect("polished");
        assert_eq!((matte.exponent, polished.exponent), (8.0, 128.0));
        // A lobe's width goes as 1/√n: 16 times the exponent, a quarter the size.
        assert!((polished.size - matte.size / 4.0).abs() < 1e-6);
        assert_eq!((matte.count, polished.count), (1, 3));
        assert!(polished.bright > matte.bright);
    }

    #[test]
    fn refuses_a_matte_exponent_above_the_polished_one() {
        let bad = FILE.replace("matte = 8", "matte = 200");
        assert!(parse("highlights.toml", &bad).is_err());
    }
}
