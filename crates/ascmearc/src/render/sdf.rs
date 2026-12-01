//! The glyph atlas's signed distance field: the atlas's slots again, each texel how far it is
//! from the edge of its slot's ink. What a morphing free glyph is drawn from
//! (`free_glyph.wgsl`): two glyphs' distances blend into the shapes between them, which their
//! coverage cannot.
//!
//! **The encoding** (`frontend::Atlas::sdf`): one byte a texel, the slots laid out as the
//! atlas's. A byte `b` is the distance `(`[`EDGE`]` - b / 255) × `[`RANGE`] slot widths,
//! positive outside the ink: the bytes reach three quarters of a cell width outside the ink
//! and a quarter inside, in steps of 1/255 of a cell width, at every font size. Farther is
//! clamped. A slot is measured alone: its neighbours' ink is not in its distances.
//!
//! **Its size**: a slot is at most [`ROWS`] texels tall ([`shrink`]), whatever the font
//! size, so making it costs about the same at every size (some 30 ms for the game's 1550
//! glyphs, 1.5 MB) and never follows the supersampled atlas to its tens of megabytes. Small
//! fonts have the supersampled atlas's two texels a pixel; a large one has fewer, which a
//! distance field bears (it is smooth, and read filtered), and the ends of a morph are drawn
//! from the glyph's own coverage.
//!
//! **How it is made**: from the supersampled coverage, by the exact Euclidean distance
//! transform of Felzenszwalb and Huttenlocher (two passes of lower envelopes of parabolas,
//! linear in the texels), run once for the distance to the ink and once for the distance to
//! the paper. A partly covered texel starts at its coverage's distance from one half, so the
//! edge lies between texels where the rasterizer put it. Distances are between texel centres
//! (a wholly inked texel beside a bare one: -1 and 1, the edge halfway), so away from the edge
//! they are up to half a texel long; where the field crosses zero is what is drawn, and that
//! is right.

use crate::frontend::{SDF_EDGE as EDGE, SDF_RANGE as RANGE};
use glam::UVec2;

/// The most texels a slot of the field is tall.
pub const ROWS: u32 = 48;

/// How many texels of the supersampled atlas (whose slots are `cell` texels) one texel of the
/// field stands for, each way: the least that keeps a slot within [`ROWS`].
pub fn shrink(cell: UVec2) -> u32 {
    cell.y.div_ceil(ROWS).max(1)
}

/// Farther than any texel of a slot is from another.
const FAR: f32 = 1e20;

/// A distance field: its bytes, its size in texels, and its slots' size in texels.
#[derive(Debug)]
pub struct Field {
    pub pixels: Vec<u8>,
    pub size: UVec2,
    pub cell: UVec2,
}

/// The distance field of an atlas's `coverage` (`size` texels, in slots of `cell` texels),
/// at one texel for every `shrink` by `shrink` texels of the coverage (their mean): its slots
/// are `cell / shrink` texels, rounded up, as many a row.
pub fn field(coverage: &[u8], size: UVec2, cell: UVec2, shrink: u32) -> Field {
    let shrink = shrink.max(1) as usize;
    let (cw, ch) = (cell.x.max(1) as usize, cell.y.max(1) as usize);
    let (columns, rows) = (size.x as usize / cw, size.y as usize / ch);
    let (w, h) = (cw.div_ceil(shrink), ch.div_ceil(shrink));
    let (width, source_width) = (columns * w, size.x as usize);
    // Bytes a texel of distance.
    let per_texel = 255.0 / (RANGE * w as f32);
    let whole = (shrink * shrink * 255) as f32;
    let mut pixels = vec![0u8; width * rows * h];
    let mut work = Work::new(w, h);
    for slot in 0..columns * rows {
        let (slot_x, slot_y) = (slot % columns, slot / columns);
        let source = |y: usize| (slot_y * ch + y) * source_width + slot_x * cw;
        if (0..ch).all(|y| coverage[source(y)..source(y) + cw].iter().all(|&a| a == 0)) {
            continue;
        }
        for y in 0..h {
            for x in 0..w {
                // What of the block lies past the slot's side is bare.
                let across = shrink.min(cw - x * shrink);
                let mut block = 0u32;
                for sy in y * shrink..((y + 1) * shrink).min(ch) {
                    let at = source(sy) + x * shrink;
                    block += (coverage[at..at + across].iter())
                        .map(|&a| u32::from(a))
                        .sum::<u32>();
                }
                let a = block as f32 / whole;
                let (outside, inside) = match a {
                    a if a >= 1.0 => (0.0, FAR),
                    a if a <= 0.0 => (FAR, 0.0),
                    a => ((0.5 - a).max(0.0).powi(2), (a - 0.5).max(0.0).powi(2)),
                };
                work.outside[y * w + x] = outside;
                work.inside[y * w + x] = inside;
            }
        }
        work.transform();
        for y in 0..h {
            let at = (slot_y * h + y) * width + slot_x * w;
            for x in 0..w {
                let i = y * w + x;
                let d = work.outside[i].sqrt() - work.inside[i].sqrt();
                let level = EDGE * 255.0 - d * per_texel;
                pixels[at + x] = level.round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    Field {
        pixels,
        size: UVec2::new(width as u32, (rows * h) as u32),
        cell: UVec2::new(w as u32, h as u32),
    }
}

/// One slot's two grids of squared distances, and the transform's scratch space.
struct Work {
    w: usize,
    h: usize,
    /// To the ink (0 inside it).
    outside: Vec<f32>,
    /// To the paper (0 on it).
    inside: Vec<f32>,
    line: Vec<f32>,
    result: Vec<f32>,
    hull: Vec<usize>,
    bounds: Vec<f32>,
}

impl Work {
    fn new(w: usize, h: usize) -> Self {
        let longest = w.max(h);
        Self {
            w,
            h,
            outside: vec![0.0; w * h],
            inside: vec![0.0; w * h],
            line: vec![0.0; longest],
            result: vec![0.0; longest],
            hull: vec![0; longest],
            bounds: vec![0.0; longest + 1],
        }
    }

    /// Both grids from their seeds to squared distances: down every column, then along every
    /// row.
    fn transform(&mut self) {
        let (w, h) = (self.w, self.h);
        for which in [false, true] {
            for x in 0..w {
                self.pass(which, x, w, h);
            }
            for y in 0..h {
                self.pass(which, y * w, 1, w);
            }
        }
    }

    /// One line of a grid (`n` texels from `start`, `step` apart) through [`squared_distances`].
    fn pass(&mut self, inside: bool, start: usize, step: usize, n: usize) {
        let grid = if inside {
            &mut self.inside
        } else {
            &mut self.outside
        };
        for i in 0..n {
            self.line[i] = grid[start + i * step];
        }
        squared_distances(
            &self.line[..n],
            &mut self.result[..n],
            &mut self.hull,
            &mut self.bounds,
        );
        for i in 0..n {
            grid[start + i * step] = self.result[i];
        }
    }
}

/// The one-dimensional transform: `out[q]` is the least `(q - p)² + seed[p]` over every `p`,
/// found as the lower envelope of the parabolas rooted at each `p` (`hull`: the parabolas of
/// the envelope; `bounds`: where each begins and ends). A seed of [`FAR`] roots none.
fn squared_distances(seed: &[f32], out: &mut [f32], hull: &mut [usize], bounds: &mut [f32]) {
    let meet = |p: usize, q: usize| {
        ((seed[q] + (q * q) as f32) - (seed[p] + (p * p) as f32)) / (2.0 * (q as f32 - p as f32))
    };
    let mut near = (0..seed.len()).filter(|&q| seed[q] < FAR);
    let Some(first) = near.next() else {
        out.fill(FAR);
        return;
    };
    let mut k = 0;
    hull[0] = first;
    bounds[0] = -FAR;
    bounds[1] = FAR;
    for q in near {
        let mut s = meet(hull[k], q);
        while k > 0 && s <= bounds[k] {
            k -= 1;
            s = meet(hull[k], q);
        }
        k += 1;
        hull[k] = q;
        bounds[k] = s;
        bounds[k + 1] = FAR;
    }
    k = 0;
    for (q, out) in out.iter_mut().enumerate() {
        while bounds[k + 1] < q as f32 {
            k += 1;
        }
        let p = hull[k];
        *out = (q as f32 - p as f32).powi(2) + seed[p];
    }
}

/// The distance a byte of the field stands for, in texels of a field whose slots are
/// `cell_width` texels wide: positive outside the ink.
#[cfg(test)]
pub fn distance(byte: u8, cell_width: u32) -> f32 {
    (EDGE - f32::from(byte) / 255.0) * RANGE * cell_width as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One slot of 16 by 16 texels, inked over the square from (4, 4) to (12, 12).
    fn square() -> (Vec<u8>, UVec2) {
        let size = UVec2::splat(16);
        let pixels = (0..16 * 16)
            .map(|i| (i % 16, i / 16))
            .map(|(x, y)| {
                if (4..12).contains(&x) && (4..12).contains(&y) {
                    255
                } else {
                    0
                }
            })
            .collect();
        (pixels, size)
    }

    #[test]
    fn a_square_is_negative_inside_and_as_far_as_its_edge_outside() {
        let (pixels, size) = square();
        let sdf = field(&pixels, size, size, 1).pixels;
        let d = |x: usize, y: usize| distance(sdf[y * 16 + x], 16);
        let near = |a: f32, b: f32| (a - b).abs() <= 16.0 / 255.0 + 1e-3;
        // A texel's distance is from its centre to the nearest texel centre across the edge.
        assert!(near(d(8, 8), -4.0), "the middle: {}", d(8, 8));
        assert!(near(d(4, 8), -1.0), "just inside: {}", d(4, 8));
        assert!(near(d(3, 8), 1.0), "just outside: {}", d(3, 8));
        assert!(near(d(0, 8), 4.0), "the slot's side: {}", d(0, 8));
        // Off a corner the distance is the diagonal's, not the larger of the two axes'.
        let corner = (2.0f32 * 4.0 * 4.0).sqrt();
        assert!(near(d(0, 0), corner), "the corner: {}", d(0, 0));
        // And it is the same on every side.
        assert_eq!(sdf[8 * 16 + 3], sdf[8 * 16 + 12]);
        assert_eq!(sdf[3 * 16 + 8], sdf[12 * 16 + 8]);
    }

    #[test]
    fn a_half_covered_texel_is_on_the_edge() {
        // A row of ink whose last texel is half covered: the edge runs through its middle.
        let pixels: Vec<u8> = (0..8 * 8)
            .map(|i| match i % 8 {
                0..3 => 255,
                3 => 128,
                _ => 0,
            })
            .collect();
        let sdf = field(&pixels, UVec2::splat(8), UVec2::splat(8), 1).pixels;
        let d = |x: usize| distance(sdf[4 * 8 + x], 8);
        assert!(d(3).abs() < 0.05, "{}", d(3));
        assert!((d(4) - 1.0).abs() < 0.05, "{}", d(4));
        assert!((d(2) + 1.0).abs() < 0.05, "{}", d(2));
    }

    #[test]
    fn slots_are_measured_alone_and_an_empty_one_is_all_far() {
        // Two slots of 8 by 8 side by side: the left all ink, the right empty.
        let pixels: Vec<u8> = (0..16 * 8)
            .map(|i| if i % 16 < 8 { 255 } else { 0 })
            .collect();
        let sdf = field(&pixels, UVec2::new(16, 8), UVec2::splat(8), 1).pixels;
        for (i, &b) in sdf.iter().enumerate() {
            let want = if i % 16 < 8 { 255 } else { 0 };
            assert_eq!(b, want, "texel {i}");
        }
    }

    #[test]
    fn a_shrunk_field_has_smaller_slots_as_many_a_row() {
        // Two slots of 9 by 9: the left inked over its middle, the right empty.
        let pixels: Vec<u8> = (0..18 * 9)
            .map(|i| (i % 18, i / 18))
            .map(|(x, y)| {
                if (2..6).contains(&x) && (2..6).contains(&y) {
                    255
                } else {
                    0
                }
            })
            .collect();
        let f = field(&pixels, UVec2::new(18, 9), UVec2::splat(9), 2);
        // 9 texels in twos: 5, the last a half one.
        assert_eq!((f.size, f.cell), (UVec2::new(10, 5), UVec2::splat(5)));
        let d = |x: usize, y: usize| distance(f.pixels[y * 10 + x], 5);
        // The ink is the field's texels 1 and 2, each way.
        assert!(d(1, 1) < 0.0 && d(2, 2) < 0.0, "{} {}", d(1, 1), d(2, 2));
        assert!(d(0, 1) > 0.0 && d(3, 2) > 0.0 && d(4, 4) > 0.0);
        assert!(
            f.pixels.chunks(10).all(|row| row[5..] == [0; 5]),
            "the empty slot"
        );
    }

    #[test]
    fn slots_stay_within_their_rows() {
        for (rows, by) in [(1, 1), (44, 1), (48, 1), (49, 2), (96, 2), (254, 6)] {
            let cell = UVec2::new(rows / 2 + 1, rows);
            assert_eq!(shrink(cell), by, "{rows} rows");
            assert!(cell.y.div_ceil(shrink(cell)) <= ROWS);
        }
    }

    #[test]
    fn the_transform_is_the_least_squared_distance() {
        let seed = [FAR, 0.0, FAR, FAR, 0.25, FAR, FAR, FAR];
        let mut out = [0.0; 8];
        squared_distances(&seed, &mut out, &mut [0; 8], &mut [0.0; 9]);
        for (q, &got) in out.iter().enumerate() {
            let want = (seed.iter().enumerate())
                .map(|(p, s)| (q as f32 - p as f32).powi(2) + s)
                .fold(FAR, f32::min);
            assert!((got - want).abs() < 1e-4, "{q}: {got} vs {want}");
        }
    }
}
