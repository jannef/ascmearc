//! Painted highlights (#3419; docs/dev/rendering.md "Painted highlights"): where on a glyph's
//! ink a shiny thing catches the light, as a few spots, the way a miniature painter places the
//! highlights of non-metallic metal.
//!
//! A glyph's strokes are read as a rounded relief: its ink (rasterised at the supersampled
//! atlas's size) blurred into a height, the height's slope the surface's normal, steepest at the
//! strokes' edges (`Highlights::round`, `steepest`). A spot goes where that surface turns the
//! light toward the eye, which looks straight down on the map: where the normal is nearest the
//! half-way vector between the light and the eye (Blinn's half vector), the highlight there
//! `(n · h)^e` with the shine's exponent `e`. The best few such places, at least `apart` from
//! each other and at least `keep` of the best one, are the spots: on the strokes' edges, ends,
//! and bends that face the light, sliding round the glyph as the light moves.
//!
//! [`Painter`] keeps each glyph's relief and the spots found for each light direction and shine
//! (in steps: [`AZIMUTHS`], [`ELEVATIONS`], [`SHINES`]), so a scene's spots are found once.

use super::atlas::{self, SUPERSAMPLE};
use ascmearc_core::content::Highlights;
use glam::{UVec2, Vec2, Vec3};
use std::collections::BTreeMap;

/// The light's direction round the glyph is taken in this many steps.
pub const AZIMUTHS: u32 = 16;
/// Its height over the floor, 0 to 90 degrees, in this many steps.
pub const ELEVATIONS: u32 = 6;
/// The shine, 0 to 1, in this many steps.
pub const SHINES: u32 = 20;

/// The most entries [`Painter`] keeps before it starts again.
const MOST_KEPT: usize = 20_000;

/// A painted highlight on a glyph: where, in 1:1 pixels from the top-left of its cell, and how
/// strong, 0 to 1 (1 where the surface faces exactly half-way between the light and the eye).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub at: Vec2,
    pub strength: f32,
}

/// A glyph's strokes as a relief, at the supersampled size: which texels are ink, and the
/// surface's normal at each (x right, y down, z toward the eye).
struct Relief {
    size: UVec2,
    ink: Vec<bool>,
    normals: Vec<Vec3>,
}

/// The reliefs and the spots found so far, for one font size.
#[derive(Default)]
pub struct Painter {
    /// The font size they were made for.
    px: f32,
    reliefs: BTreeMap<char, Option<Relief>>,
    spots: BTreeMap<(char, u8, u8, u8), Vec<Spot>>,
}

/// The light's direction, a unit vector toward it (x right, y down on the screen, z up from the
/// floor toward the eye), as its steps: azimuth, elevation.
pub fn light_steps(light: Vec3) -> (u8, u8) {
    let l = light.normalize_or(Vec3::Z);
    let turn = l.y.atan2(l.x).rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU;
    let azimuth = (turn * AZIMUTHS as f32).round() as u32 % AZIMUTHS;
    let up = l.z.clamp(0.0, 1.0).asin() / std::f32::consts::FRAC_PI_2;
    let elevation = ((up * ELEVATIONS as f32) as u32).min(ELEVATIONS - 1);
    (azimuth as u8, elevation as u8)
}

/// The direction a light's steps stand for (the middle of its elevation's step).
fn light_of(azimuth: u8, elevation: u8) -> Vec3 {
    let turn = f32::from(azimuth) / AZIMUTHS as f32 * std::f32::consts::TAU;
    let up = (f32::from(elevation) + 0.5) / ELEVATIONS as f32 * std::f32::consts::FRAC_PI_2;
    Vec3::new(turn.cos() * up.cos(), turn.sin() * up.cos(), up.sin())
}

/// A shine's step, and the shine it stands for.
pub fn shine_step(shine: f32) -> u8 {
    (shine.clamp(0.0, 1.0) * SHINES as f32).round() as u8
}

fn shine_of(step: u8) -> f32 {
    f32::from(step) / SHINES as f32
}

impl Painter {
    /// The spots of glyph `c` (at font size `px`) of shine `shine` under a light toward `light`,
    /// by the numbers `h`: none for a matte thing or a blank glyph.
    pub fn spots(
        &mut self,
        font: &fontdue::Font,
        px: f32,
        h: &Highlights,
        c: char,
        light: Vec3,
        shine: f32,
    ) -> &[Spot] {
        if self.px != px || self.spots.len() > MOST_KEPT {
            *self = Self {
                px,
                ..Self::default()
            };
        }
        let (azimuth, elevation) = light_steps(light);
        let step = shine_step(shine);
        let key = (c, azimuth, elevation, step);
        if !self.spots.contains_key(&key) {
            let relief = (self.reliefs.entry(c)).or_insert_with(|| relief(font, px, c, h));
            let found = match (relief, h.paint(shine_of(step))) {
                (Some(relief), Some(paint)) => find(
                    relief,
                    light_of(azimuth, elevation),
                    paint.exponent,
                    usize::from(paint.count),
                    h,
                ),
                _ => Vec::new(),
            };
            self.spots.insert(key, found);
        }
        &self.spots[&key]
    }
}

/// `c`'s relief at font size `px`; `None` for a blank.
fn relief(font: &fontdue::Font, px: f32, c: char, h: &Highlights) -> Option<Relief> {
    let bitmap = atlas::rasterize(font, px, &[c], SUPERSAMPLE);
    let size = bitmap.cell;
    let (w, ht) = (size.x as usize, size.y as usize);
    // The slot is the bitmap's first; with one glyph its row is the bitmap's width.
    let stride = bitmap.size.x as usize;
    let coverage: Vec<f32> = (0..w * ht)
        .map(|i| f32::from(bitmap.pixels[(i / w) * stride + i % w]) / 255.0)
        .collect();
    let ink: Vec<bool> = coverage.iter().map(|&v| v >= 0.5).collect();
    if !ink.iter().any(|&i| i) {
        return None;
    }
    let height = blur(&coverage, w, ht, h.round * size.y as f32);
    let at = |x: isize, y: isize| {
        let (x, y) = (x.clamp(0, w as isize - 1), y.clamp(0, ht as isize - 1));
        height[y as usize * w + x as usize]
    };
    let slopes: Vec<Vec2> = (0..w * ht)
        .map(|i| {
            let (x, y) = ((i % w) as isize, (i / w) as isize);
            Vec2::new(at(x + 1, y) - at(x - 1, y), at(x, y + 1) - at(x, y - 1)) * 0.5
        })
        .collect();
    let steepest = (slopes.iter().zip(&ink))
        .filter(|(_, ink)| **ink)
        .map(|(s, _)| s.length())
        .fold(0.0, f32::max);
    // The steepest slope on the ink stands `steepest` degrees.
    let k = h.steepest.to_radians().tan() / steepest.max(1e-6);
    let normals = (slopes.iter())
        .map(|s| Vec3::new(-k * s.x, -k * s.y, 1.0).normalize())
        .collect();
    Some(Relief { size, ink, normals })
}

/// `values` (`w` × `h`) blurred by a Gaussian of `sigma` texels, edges clamped.
fn blur(values: &[f32], w: usize, h: usize, sigma: f32) -> Vec<f32> {
    let sigma = sigma.max(0.5);
    let reach = (sigma * 3.0).ceil() as isize;
    let weights: Vec<f32> = (-reach..=reach)
        .map(|d| (-(d * d) as f32 / (2.0 * sigma * sigma)).exp())
        .collect();
    let total: f32 = weights.iter().sum();
    let pass = |src: &[f32], horizontal: bool| -> Vec<f32> {
        (0..w * h)
            .map(|i| {
                let (x, y) = ((i % w) as isize, (i / w) as isize);
                let sum: f32 = (-reach..=reach)
                    .zip(&weights)
                    .map(|(d, wt)| {
                        let (sx, sy) = if horizontal { (x + d, y) } else { (x, y + d) };
                        let sx = sx.clamp(0, w as isize - 1) as usize;
                        let sy = sy.clamp(0, h as isize - 1) as usize;
                        src[sy * w + sx] * wt
                    })
                    .sum();
                sum / total
            })
            .collect()
    };
    pass(&pass(values, true), false)
}

/// The spots of `relief` under a light toward `light` at exponent `exponent`: at most `count`.
fn find(relief: &Relief, light: Vec3, exponent: f32, count: usize, h: &Highlights) -> Vec<Spot> {
    let half = (light + Vec3::Z).normalize_or(Vec3::Z);
    let w = relief.size.x as usize;
    let mut lit: Vec<(f32, usize)> = (relief.normals.iter().enumerate())
        .filter(|&(i, _)| relief.ink[i])
        .map(|(i, n)| (n.dot(half).max(0.0).powf(exponent), i))
        .filter(|&(v, _)| v > 1e-3)
        .collect();
    // Brightest first; a tie goes to the texel first in reading order, so the same light
    // always finds the same spots.
    lit.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let apart = h.apart * relief.size.y as f32;
    let mut taken: Vec<(Vec2, f32)> = Vec::new();
    for (v, i) in lit {
        if taken.len() >= count {
            break;
        }
        if let Some(&(_, best)) = taken.first()
            && v < best * h.keep
        {
            break;
        }
        let at = Vec2::new((i % w) as f32 + 0.5, (i / w) as f32 + 0.5);
        if taken.iter().all(|(t, _)| t.distance(at) >= apart) {
            taken.push((at, v));
        }
    }
    (taken.into_iter())
        .map(|(at, v)| Spot {
            at: at / SUPERSAMPLE as f32,
            strength: v,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::atlas::Font;

    fn numbers() -> Highlights {
        ascmearc_assets::content()
            .expect("builtin content")
            .highlights()
            .to_owned()
    }

    fn spots(c: char, light: Vec3, shine: f32) -> Vec<Spot> {
        let font = Font::of(&atlas::glyph_set([])).expect("font");
        let mut painter = Painter::default();
        painter
            .spots(&font.0, 20.0, &numbers(), c, light, shine)
            .to_vec()
    }

    /// A low light from the left puts the highlight on the left edge of a `|`, from the right on
    /// its right: the spots slide round the glyph with the light. (Not an `O`: the inner edge of
    /// its far side faces the light too, as a real ring's does.)
    #[test]
    fn the_spots_face_the_light() {
        let from = |x: f32| spots('|', Vec3::new(x, 0.0, 0.3).normalize(), 1.0);
        let (left, right) = (from(-1.0), from(1.0));
        let middle = |s: &[Spot]| s.iter().map(|s| s.at.x).sum::<f32>() / s.len() as f32;
        assert!(!left.is_empty() && !right.is_empty());
        assert!(middle(&left) < middle(&right), "{left:?} {right:?}");
    }

    #[test]
    fn a_matte_thing_has_none_and_a_polished_one_more_than_a_dull_one() {
        let light = Vec3::new(-1.0, -1.0, 1.0).normalize();
        assert!(spots('#', light, 0.0).is_empty());
        assert!(spots('#', light, 1.0).len() >= spots('#', light, 0.3).len());
        assert!(spots(' ', light, 1.0).is_empty(), "a blank has no ink");
    }

    #[test]
    fn a_light_keeps_its_steps() {
        for (a, e) in [(0, 0), (5, 2), (15, 5)] {
            assert_eq!(light_steps(light_of(a, e)), (a, e));
        }
    }
}
