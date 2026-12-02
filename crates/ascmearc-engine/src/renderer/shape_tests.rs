//! Shape light (`shape.wgsl`, #2293) on a real device: a bar of white ink two pixels wide in the
//! second of four wall cells of four pixels, lit flat cell by cell (each wall takes its own
//! light) and brighter to the left, so the light falls across the bar from its left.

use super::tests::{frame, linear};
use super::*;
use crate::frontend::{
    Atlas, Bitmap, Cells, GLYPH_CRISP, GLYPH_SHAPED, GlyphVertex, Light, LightGrid, light_lean_at,
};

const SIZE: [u32; 2] = [16, 4];
const WHITE: [u8; 4] = [255, 255, 255, 255];
const BLACK: [u8; 4] = [0, 0, 0, 255];
const STRENGTH: f32 = 0.3;
const RIM: f32 = 0.1;
const BEVEL: f32 = 1.0;
const LEAN: f32 = 0.5;
const TILT: f32 = 0.2;

/// Slot 1: ink in its columns 1 and 2; its distance field a byte a column (outside 0.5, inside
/// 0.875). Slot 0 far from any ink.
fn bar(ink: u8, edge: u8) -> Bitmap {
    Bitmap {
        size: [8, 4],
        pixels: [0, 0, 0, 0, edge, ink, ink, edge].repeat(4),
    }
}

/// The light grid: walls, lit, each column of texels (margin included) its own level.
fn grid() -> LightGrid {
    let levels = [1.0f32, 1.0, 0.8, 0.4, 0.2, 0.2];
    let mut light = Vec::new();
    for _ in 0..3 {
        for level in levels {
            light.extend([level, level, level, 1.0].map(f32::to_ne_bytes).concat());
        }
    }
    LightGrid {
        size: [6, 3],
        light,
        flags: [1 | 2, 128, 0, 0].repeat(18),
    }
}

/// The four cells, black on black but for the bar in the second (`inked`), white; shape light
/// at `strength` and `rim`.
fn map(inked: bool, strength: f32, rim: f32) -> Frame {
    let mut frame = frame();
    frame.atlas = Some(Atlas {
        crisp: bar(255, 0),
        smooth: bar(255, 0),
        sdf: bar(223, 128),
    });
    let p = &mut frame.map.params;
    p.cell_size = [4.0; 2];
    p.grid_size = [4, 1];
    p.clip_max = [16.0, 4.0];
    p.sdf_cell = [4.0; 2];
    p.sdf_scale = 1.0;
    p.shape_strength = strength;
    p.shape_rim = rim;
    p.shape_bevel = BEVEL;
    p.shape_lean = LEAN;
    p.shape_tilt = TILT;
    let mut cells = Cells {
        size: [4, 1],
        glyphs: vec![0; 16],
        fg: BLACK.repeat(4),
        bg: BLACK.repeat(4),
        anims: vec![0; 16],
    };
    if inked {
        cells.glyphs[4] = 1;
        cells.fg[4..8].copy_from_slice(&WHITE);
    }
    frame.map.cells = Some(cells);
    frame.light = Some(Light::Grid(grid()));
    let g = &mut frame.glyphs.params;
    g.clip_max = [16.0, 4.0];
    g.cell_size = [4.0; 2];
    g.sdf_cell = [4.0; 2];
    g.sdf_scale = 1.0;
    g.shape_bevel = BEVEL;
    g.shape_tilt = TILT;
    frame
}

fn drawn(gpu: &Gpu, frame: &Frame) -> Vec<[u8; 4]> {
    let mut renderer = Renderer::new(gpu, OFFSCREEN_FORMAT);
    renderer.take(&mut frame.clone());
    let target = Offscreen::new(gpu, SIZE);
    renderer.draw(target.view(), SIZE);
    let pixels = target.read(gpu).unwrap();
    pixels.as_chunks::<4>().0.to_vec()
}

/// The red of the bar's two columns (pixels 5 and 6 of the second row).
fn bar_red(picture: &[[u8; 4]]) -> [i32; 2] {
    [5, 6].map(|x| i32::from(picture[16 + x][0]))
}

/// The side of the bar facing the brighter cell is brighter, the far side darker; off, the two
/// are alike.
#[test]
fn a_stroke_facing_the_light_is_brighter_in_basic_light() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let [near, far] = bar_red(&drawn(&gpu, &map(true, STRENGTH, RIM)));
    let [plain, other] = bar_red(&drawn(&gpu, &map(true, 0.0, 0.0)));
    assert_eq!(plain, other, "off, the light leans nowhere");
    assert!(near > plain && far < plain, "{near} {plain} {far}");
}

/// The tilt lights the glyph's half toward the light more and its far half less, on top of
/// the bevel: the bar's far column darker with it than without, the near one no darker.
#[test]
fn the_tilt_lights_the_half_toward_the_light() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let tilted = |tilt: f32| {
        let mut frame = map(true, STRENGTH, RIM);
        frame.map.params.shape_tilt = tilt;
        bar_red(&drawn(&gpu, &frame))
    };
    let [near, far] = tilted(0.6);
    let [flat_near, flat_far] = tilted(0.0);
    assert!(
        far < flat_far && near >= flat_near,
        "{near} {flat_near} {far} {flat_far}"
    );
}

/// In even light nothing changes, whatever the strength.
#[test]
fn in_even_light_shape_light_changes_nothing() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let even = |strength: f32| {
        let mut frame = map(true, strength, RIM);
        let mut grid = grid();
        let level = 0.6f32.to_ne_bytes();
        for texel in grid.light.chunks_mut(16) {
            for c in 0..3 {
                texel[c * 4..c * 4 + 4].copy_from_slice(&level);
            }
        }
        frame.light = Some(Light::Grid(grid));
        drawn(&gpu, &frame)
    };
    assert_eq!(even(STRENGTH), even(0.0));
}

/// A glyph is lit by its shape the same as a free glyph (a creature on the move) as in its
/// cell: the bar drawn by the console, and drawn as a free glyph over an empty cell in the
/// colour the console gives it without shape light, with the lean `light_lean_at` gives at the
/// cell's centre, match within a step.
#[test]
fn a_free_glyph_is_lit_by_its_shape_as_its_cell_would_be() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let in_cell = drawn(&gpu, &map(true, STRENGTH, RIM));
    let unshaped = drawn(&gpu, &map(true, 0.0, 0.0))[16 + 5];
    let grid = grid();
    let lean = light_lean_at(|t| grid.luma(t), [2.5, 1.5], [4.0; 2], LEAN);
    assert!(lean[0] < 0.0 && lean[1] == 0.0, "{lean:?}");
    let mut free = map(false, STRENGTH, RIM);
    let color = [
        linear(unshaped[0]),
        linear(unshaped[1]),
        linear(unshaped[2]),
        1.0,
    ];
    let corners = [[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]];
    let vertices = corners.map(|local: [f32; 2]| GlyphVertex {
        position: [4.0 + local[0], local[1]],
        local,
        color,
        glyph: [1, GLYPH_CRISP | GLYPH_SHAPED, 0, 0],
        shape: [lean[0], lean[1], STRENGTH, RIM],
        ..GlyphVertex::default()
    });
    free.glyphs.vertices = Some(vertices.to_vec());
    free.glyphs.split = u32::MAX;
    let as_free = drawn(&gpu, &free);
    for x in 4..8 {
        for y in 0..4 {
            let (a, b) = (in_cell[y * 16 + x], as_free[y * 16 + x]);
            for c in 0..3 {
                let step = (i32::from(a[c]) - i32::from(b[c])).abs();
                assert!(step <= 1, "({x}, {y}): {a:?} {b:?}");
            }
        }
    }
    let [near, far] = bar_red(&as_free);
    assert!(near > far, "{near} {far}");
}

/// Between cells the lean passes smoothly from one cell's to the next; at a cell's centre it is
/// the cell's own, and a cell not lit leans nowhere.
#[test]
fn the_lean_between_cells_is_their_leans_weighed() {
    let grid = grid();
    let luma = |t| grid.luma(t);
    let cell = [4.0; 2];
    let own = |t| crate::frontend::light_lean(luma, t, cell, LEAN);
    assert_eq!(light_lean_at(luma, [2.5, 1.5], cell, LEAN), own([2, 1]));
    let half = light_lean_at(luma, [3.0, 1.5], cell, LEAN);
    let [a, b] = [own([2, 1]), own([3, 1])];
    assert!(
        (half[0] - 0.5 * (a[0] + b[0])).abs() < 1e-6,
        "{half:?} {a:?} {b:?}"
    );
    assert_eq!(own([9, 9]), [0.0; 2]);
}
