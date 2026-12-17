//! The glyph atlas's hulls (#3600, `frontend::Atlas::hull`): each slot filled to the convex hull
//! of its ink, the solid shape a shrink-wrapped caster's shadow takes (a column's ring, a `U`'s
//! hollow filled; `console.wgsl`'s `cast_at`). Laid out as the distance field is, at most
//! [`super::sdf::ROWS`] texels a slot tall, so it costs about the same at every font size; made
//! once an atlas, with the field ([`super::atlas::GlyphAtlas::take_bitmaps`]).

use glam::{IVec2, UVec2, Vec2};

/// A texel of the coverage this covered is ink, for the hull.
const INK: u8 = 64;

/// The hulls of an atlas's `coverage` (`size` texels, in slots of `cell` texels), a texel for
/// every `shrink` by `shrink` of it, the slots `cell / shrink` texels (rounded up) and as many a
/// row: inside a slot's hull 255, outside 0, a texel on its edge by how much of it lies inside.
pub fn hulls(coverage: &[u8], size: UVec2, cell: UVec2, shrink: u32) -> Vec<u8> {
    let (cw, ch, shrink) = (cell.x.max(1), cell.y.max(1), shrink.max(1));
    let (columns, rows) = (size.x / cw, size.y / ch);
    let (w, h) = (cw.div_ceil(shrink), ch.div_ceil(shrink));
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
            // The texel's centre in the coverage's texels; its edge a texel of its own wide.
            let at = (Vec2::new(x as f32, y as f32) + 0.5) * shrink as f32;
            let inside = 0.5 - outside(&hull, at) / shrink as f32;
            let i = (out_corner.y + y) * columns * w + out_corner.x + x;
            out[i as usize] = (inside.clamp(0.0, 1.0) * 255.0).round() as u8;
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
        let at = |x: usize, y: usize| hull[y * 8 + x];
        // The hollow between the posts, open at the top, is filled.
        assert_eq!(at(3, 2), 255);
        assert_eq!(at(4, 5), 255);
        // Outside the ink's bounds nothing is.
        assert_eq!(at(0, 3), 0);
        assert_eq!(at(3, 7), 0);
        assert_eq!(at(3, 0), 0);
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
        assert_eq!(at(5, 1), 255, "the hollow");
    }
}
