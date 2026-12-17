//! The glyph atlas's hulls (#3600, `frontend::Atlas::hull`): the distance to the convex hull of
//! each slot's ink, the footprint a shrink-wrapped caster's shadow is swept from (a column's
//! ring, a `U`'s hollow filled; `sky_shadow.wgsl`'s `profile`). Encoded and laid out as the ink's
//! distance field ([`super::sdf`]), at most [`super::sdf::ROWS`] texels a slot tall, so it costs
//! about the same at every font size; made once an atlas, with the field
//! ([`super::atlas::GlyphAtlas::take_bitmaps`]).

use crate::frontend::{SDF_EDGE, SDF_RANGE};
use glam::{IVec2, UVec2, Vec2};

/// A texel of the coverage this covered is ink, for the hull.
const INK: u8 = 64;

/// The hulls of an atlas's `coverage` (`size` texels, in slots of `cell` texels), a texel for
/// every `shrink` by `shrink` of it, the slots `cell / shrink` texels (rounded up) and as many a
/// row: each the distance from its centre to the edge of its slot's ink's hull, as the ink's
/// field has it (`sdf::field`); outside, the most it lies past any edge's line (at most the
/// true distance, less past a corner). A slot with no ink is far everywhere (0).
pub fn hulls(coverage: &[u8], size: UVec2, cell: UVec2, shrink: u32) -> Vec<u8> {
    let (cw, ch, shrink) = (cell.x.max(1), cell.y.max(1), shrink.max(1));
    let (columns, rows) = (size.x / cw, size.y / ch);
    let (w, h) = (cw.div_ceil(shrink), ch.div_ceil(shrink));
    // Bytes a texel of the coverage's.
    let per_texel = 255.0 / (SDF_RANGE * w as f32 * shrink as f32);
    let mut out = vec![0u8; (columns * w * rows * h) as usize];
    for slot in 0..columns * rows {
        let corner = UVec2::new(slot % columns * cw, slot / columns * ch);
        // The ends of each row's ink, their texels' corners: all the hull needs.
        let mut points = Vec::new();
        for y in 0..ch {
            let row = ((corner.y + y) * size.x + corner.x) as usize;
            let ink = |x: &u32| coverage[row + *x as usize] >= INK;
            if let (Some(first), Some(last)) = ((0..cw).find(ink), (0..cw).rev().find(ink)) {
                let [a, b] = [first, last + 1].map(|x| x as i32);
                let y = y as i32;
                points.extend([(a, y), (a, y + 1), (b, y), (b, y + 1)].map(IVec2::from));
            }
        }
        let hull = convex_hull(points);
        if hull.len() < 3 {
            continue;
        }
        let out_corner = UVec2::new(slot % columns * w, slot / columns * h);
        for (x, y) in (0..h).flat_map(|y| (0..w).map(move |x| (x, y))) {
            // The texel's centre in the coverage's texels.
            let at = (Vec2::new(x as f32, y as f32) + 0.5) * shrink as f32;
            let level = SDF_EDGE * 255.0 - outside(&hull, at) * per_texel;
            let i = (out_corner.y + y) * columns * w + out_corner.x + x;
            out[i as usize] = level.round().clamp(0.0, 255.0) as u8;
        }
    }
    out
}

/// The convex hull of `points` (Andrew's monotone chain), its interior on the left of each
/// edge, no point on an edge.
fn convex_hull(mut points: Vec<IVec2>) -> Vec<IVec2> {
    points.sort_by_key(|p| (p.x, p.y));
    points.dedup();
    if points.len() < 3 {
        return points;
    }
    let turn = |o: IVec2, a: IVec2, b: IVec2| (a - o).perp_dot(b - o);
    let mut hull: Vec<IVec2> = Vec::with_capacity(2 * points.len());
    for pass in [points.clone(), points.into_iter().rev().collect()] {
        let start = hull.len();
        for p in pass {
            while hull.len() >= start + 2
                && turn(hull[hull.len() - 2], hull[hull.len() - 1], p) <= 0
            {
                hull.pop();
            }
            hull.push(p);
        }
        hull.pop();
    }
    hull
}

/// How far `p` lies outside the convex polygon `hull`: the most it lies past any of its edges'
/// lines, negative inside.
fn outside(hull: &[IVec2], p: Vec2) -> f32 {
    let mut most = f32::MIN;
    for (i, &a) in hull.iter().enumerate() {
        let edge = (hull[(i + 1) % hull.len()] - a).as_vec2();
        most = most.max(-edge.perp_dot(p - a.as_vec2()) / edge.length());
    }
    most
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A `U` in a slot of 8 × 8 texels: two posts and a foot.
    fn letter_u() -> Vec<u8> {
        let mut c = vec![0u8; 64];
        for y in 1..7 {
            c[y * 8 + 1] = 255;
            c[y * 8 + 6] = 255;
        }
        for x in 1..7 {
            c[6 * 8 + x] = 255;
        }
        c
    }

    #[test]
    fn a_hollow_is_filled_and_nothing_outside_the_ink_is() {
        let hull = hulls(&letter_u(), UVec2::splat(8), UVec2::splat(8), 1);
        let edge = SDF_EDGE * 255.0;
        let inside = |x: usize, y: usize| f32::from(hull[y * 8 + x]) > edge;
        // The hollow between the posts, open at the top, is filled.
        assert!(inside(3, 2) && inside(4, 5));
        // Outside the ink's bounds nothing is, and a texel further out is further.
        assert!(!inside(0, 3) && !inside(3, 7) && !inside(3, 0));
        assert!(hull[3 * 8] < hull[3 * 8 + 1]);
    }

    #[test]
    fn a_shrunk_hull_has_smaller_slots_as_many_a_row() {
        // Two slots side by side, the `U` in the second: each 4 × 4 texels after.
        let mut two = vec![0u8; 128];
        for (i, &c) in letter_u().iter().enumerate() {
            two[i / 8 * 16 + 8 + i % 8] = c;
        }
        let hull = hulls(&two, UVec2::new(16, 8), UVec2::splat(8), 2);
        assert_eq!(hull.len(), 32);
        let at = |x: usize, y: usize| hull[y * 8 + x];
        assert!(
            (0..4).all(|y| (0..4).all(|x| at(x, y) == 0)),
            "the blank slot"
        );
        assert!(f32::from(at(5, 1)) > SDF_EDGE * 255.0, "the hollow");
    }
}
