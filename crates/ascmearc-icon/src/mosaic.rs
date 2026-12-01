//! The mosaic: the painting sampled on a glyph grid, each cell one JuliaMono glyph in the
//! painting's colour on a darker background of the same colour, as the game's own cells are.
//! The glyph is picked by how dense the painting is there (its material's ramp), and the
//! cells just outside the cone's flanks hold the strokes that outline it.
//!
//! Every grid is drawn with the same cell, [`CELL`], whatever the output size: the canvas is
//! `across` cells wide and is scaled to the output afterwards (`finish.rs`), so a glyph is
//! always the font's own shape and never a few hinted pixels.

use crate::color::{lerp, mix, scale};
use crate::paint::{Material, Sample, Scene};
use crate::spec::{Rgb, Spec};
use std::collections::BTreeMap;

/// A cell of the canvas, in pixels: twice as high as wide.
pub const CELL: [usize; 2] = [16, 32];

/// A square picture in linear light, with what of it glows.
#[derive(Clone, Debug)]
pub struct Canvas {
    pub side: usize,
    pub color: Vec<Rgb>,
    pub glow: Vec<Rgb>,
}

/// How far `size` is from `from` towards `to`, 0 to 1, by octaves (`from` above `to`).
fn octaves(size: u32, from: u32, to: u32) -> f32 {
    let ln = |n: u32| (n.max(1) as f32).ln();
    if from <= to {
        return 0.0;
    }
    ((ln(from) - ln(size)) / (ln(from) - ln(to))).clamp(0.0, 1.0)
}

/// What a cell shows.
struct Cell {
    glyph: char,
    ink: Rgb,
    ground: Rgb,
    glow: f32,
}

/// The mosaic for a picture `size` pixels wide.
pub fn draw(spec: &Spec, font: &fontdue::Font, size: u32) -> Canvas {
    let view = &spec.view;
    let across = spec.across(size) as usize;
    let rows = across / 2;
    let near = octaves(size, view.near_below, view.nearest);
    let zoom = lerp(1.0, view.zoom, near);
    let [large, small] = view.background_sizes;
    // The share is of the colour as the eye reads it (sRGB), so in light it is its power.
    let keep = lerp(
        view.background[0],
        view.background[1],
        octaves(size, large, small),
    )
    .powf(2.2);
    let coarse = across as u32 <= view.coarse_across;
    let scene = Scene {
        spec,
        fat: lerp(1.0, view.fatten, near),
        lava: size > view.no_lava,
        stars: across as u32 >= view.stars_across,
    };
    // A cell's middle in the painting: the view closes in on the crater.
    let rim = spec.cone.rim;
    let place = |col: usize, row: usize| {
        let at = [
            (col as f32 + 0.5) / across as f32,
            (row as f32 + 0.5) / rows as f32,
        ];
        [0, 1].map(|i| rim[i] + (at[i] - rim[i]) / zoom)
    };
    let samples: Vec<Sample> = (0..rows)
        .flat_map(|row| (0..across).map(move |col| (col, row)))
        .map(|(col, row)| scene.sample(place(col, row)))
        .collect();
    let solid = |s: &Sample| !matches!(s.material, Material::Sky | Material::Smoke);
    let ramps = &spec.ramps;
    let pick = |ramp: &str, level: f32| {
        let n = ramp.chars().count();
        let i = ((level * n as f32) as usize).min(n - 1);
        ramp.chars().nth(i).unwrap_or(' ')
    };

    let mut glyphs = Glyphs::new(font);
    let side = across * CELL[0];
    let mut canvas = Canvas {
        side,
        color: vec![[0.0; 3]; side * side],
        glow: vec![[0.0; 3]; side * side],
    };
    for row in 0..rows {
        for col in 0..across {
            let sample = &samples[row * across + col];
            let neighbour = |dx: isize| {
                (col.checked_add_signed(dx).filter(|c| *c < across))
                    .map(|c| &samples[row * across + c])
                    .filter(|s| solid(s))
            };
            let kept = (keep * sample.ground).min(1.0);
            let ground = mix(sample.under, scale(sample.color, kept), sample.cover);
            // The flank's stroke, in the cell just outside the cone: on the sky's own
            // background, so the stroke is the outline.
            let flank = if solid(sample) {
                None
            } else if let Some(rock) = neighbour(1) {
                Some((&ramps.left, &ramps.left_block, rock))
            } else {
                neighbour(-1).map(|rock| (&ramps.right, &ramps.right_block, rock))
            };
            let cell = match flank {
                Some((_, block, rock)) if coarse => Cell {
                    glyph: pick(block, 0.0),
                    ink: rock.color,
                    ground,
                    glow: 0.0,
                },
                Some((stroke, _, _)) => Cell {
                    glyph: pick(stroke, 0.0),
                    ink: scale(
                        spec.cone.edge,
                        0.5 + 0.5 * scene.light(place(col, row), 0.3),
                    ),
                    ground,
                    glow: 0.0,
                },
                None => {
                    let ramp = match sample.material {
                        Material::Sky => &ramps.sky,
                        Material::Smoke => &ramps.smoke,
                        Material::Rock => &ramps.rock,
                        Material::Lava => &ramps.lava,
                        Material::Crater => &ramps.crater,
                    };
                    let ink = match sample.material {
                        Material::Sky => sample.color,
                        _ => mix(sample.under, sample.color, sample.cover.sqrt()),
                    };
                    Cell {
                        glyph: pick(ramp, sample.level),
                        ink,
                        ground,
                        glow: sample.glow,
                    }
                }
            };
            glyphs.stamp(&mut canvas, [col, row], &cell);
        }
    }
    canvas
}

/// A glyph's coverage in a cell: one value a pixel, row by row.
type Coverage = Vec<f32>;

/// The font at the canvas's cell size, each glyph rasterized once.
struct Glyphs<'a> {
    font: &'a fontdue::Font,
    px: f32,
    baseline: f32,
    cache: BTreeMap<char, Coverage>,
}

impl<'a> Glyphs<'a> {
    /// The size at which a glyph's advance is a cell's width, its line centred in the cell.
    fn new(font: &'a fontdue::Font) -> Self {
        let advance = font.metrics('#', 100.0).advance_width.max(1.0);
        let px = CELL[0] as f32 * 100.0 / advance;
        let (ascent, descent) = (font.horizontal_line_metrics(px))
            .map_or((px * 0.8, -px * 0.2), |l| (l.ascent, l.descent));
        Self {
            font,
            px,
            baseline: ((CELL[1] as f32 - (ascent - descent)) / 2.0 + ascent).round(),
            cache: BTreeMap::new(),
        }
    }

    fn coverage(&mut self, glyph: char) -> &Coverage {
        let (font, px, baseline) = (self.font, self.px, self.baseline);
        self.cache.entry(glyph).or_insert_with(|| {
            let mut cell = vec![0.0; CELL[0] * CELL[1]];
            let (metrics, bitmap) = font.rasterize(glyph, px);
            let left = metrics.xmin as isize;
            let top = baseline as isize - metrics.ymin as isize - metrics.height as isize;
            for (i, value) in bitmap.iter().enumerate() {
                let x = left + (i % metrics.width.max(1)) as isize;
                let y = top + (i / metrics.width.max(1)) as isize;
                if (0..CELL[0] as isize).contains(&x) && (0..CELL[1] as isize).contains(&y) {
                    cell[y as usize * CELL[0] + x as usize] = f32::from(*value) / 255.0;
                }
            }
            cell
        })
    }

    /// Draws `cell` at grid place `at`.
    fn stamp(&mut self, canvas: &mut Canvas, at: [usize; 2], cell: &Cell) {
        let side = canvas.side;
        let coverage = self.coverage(cell.glyph);
        for y in 0..CELL[1] {
            let line = (at[1] * CELL[1] + y) * side + at[0] * CELL[0];
            for x in 0..CELL[0] {
                let color = mix(cell.ground, cell.ink, coverage[y * CELL[0] + x]);
                canvas.color[line + x] = color;
                canvas.glow[line + x] = scale(color, cell.glow);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_size_is_as_near_as_its_octaves_say() {
        assert_eq!(octaves(128, 128, 16), 0.0);
        assert_eq!(octaves(1024, 128, 16), 0.0);
        assert_eq!(octaves(16, 128, 16), 1.0);
        assert_eq!(octaves(8, 128, 16), 1.0);
        assert!((octaves(32, 128, 16) - 2.0 / 3.0).abs() < 1e-6);
        assert_eq!(octaves(64, 16, 16), 0.0);
    }
}
