//! A faint colour variation over wide fields of one terrain (#3147; docs/dev/rendering.md
//! "The effects, one line each"): a terrain with a `tint` in its data has its colours lightened or darkened, and
//! leaned a little warmer or cooler (a yellower or a bluer green on grass), by up to that share,
//! picked by its cell's position. Two values do it, each a smooth noise over a few cells with a
//! little of the cell's own hash in it, so a field reads as texture, never as stripes or static.
//! Presentation only: no rule reads it, and the same cell always has the same colours.

use ascmearc_core::color::Rgb;
use ascmearc_core::geom::Pos;

/// The span of the smooth noise's lattice, in cells: patches about this wide.
const SPAN: i32 = 5;
/// How much of a value is the cell's own hash (the rest the smooth noise).
const GRAIN: f32 = 0.35;

/// `c` at `p` on a terrain whose `tint` is `amount` (0 leaves it as it is).
pub(super) fn tinted(c: Rgb, amount: f32, p: Pos) -> Rgb {
    if amount <= 0.0 {
        return c;
    }
    let light = value(p, 0x6c8e_9cf5) * amount;
    let warm = value(p, 0x2545_f491) * amount * 0.5;
    let scale = |v: u8, f: f32| (f32::from(v) * (1.0 + f)).round().clamp(0.0, 255.0) as u8;
    Rgb::new(
        scale(c.r, light + warm),
        scale(c.g, light),
        scale(c.b, light - warm),
    )
}

/// A value in -1..=1 at `p`: a smooth value noise over a lattice of `SPAN` cells, with `GRAIN`
/// of the cell's own hash.
fn value(p: Pos, seed: u32) -> f32 {
    let (cx, cy) = (p.x.div_euclid(SPAN), p.y.div_euclid(SPAN));
    let ease = |t: i32| {
        let t = t as f32 / SPAN as f32;
        t * t * (3.0 - 2.0 * t)
    };
    let (tx, ty) = (ease(p.x.rem_euclid(SPAN)), ease(p.y.rem_euclid(SPAN)));
    let at = |x: i32, y: i32| hash(x, y, seed);
    let top = at(cx, cy) + (at(cx + 1, cy) - at(cx, cy)) * tx;
    let bottom = at(cx, cy + 1) + (at(cx + 1, cy + 1) - at(cx, cy + 1)) * tx;
    let smooth = top + (bottom - top) * ty;
    smooth * (1.0 - GRAIN) + hash(p.x, p.y, seed ^ 0x9e37_79b9) * GRAIN
}

/// A hash of a lattice point in -1..=1.
fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let h = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77) ^ seed;
    let h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    let h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    let h = h ^ (h >> 15);
    (h >> 8) as f32 / (1u32 << 23) as f32 - 1.0
}

#[cfg(test)]
mod tests {
    use super::*;

    const GRASS: Rgb = Rgb::new(34, 64, 26);

    #[test]
    fn a_cell_always_has_the_same_colour_and_cells_differ() {
        let cells = (0..40).map(|i| Pos::new(i * 7 - 90, i * 3 - 40));
        let first: Vec<Rgb> = cells.clone().map(|p| tinted(GRASS, 0.1, p)).collect();
        let again: Vec<Rgb> = cells.map(|p| tinted(GRASS, 0.1, p)).collect();
        assert_eq!(first, again);
        assert!(first.iter().any(|c| *c != first[0]), "the colours vary");
    }

    #[test]
    fn a_terrain_without_a_tint_is_unchanged() {
        for p in [Pos::new(0, 0), Pos::new(-13, 7), Pos::new(240, 119)] {
            assert_eq!(tinted(GRASS, 0.0, p), GRASS);
        }
    }
}
