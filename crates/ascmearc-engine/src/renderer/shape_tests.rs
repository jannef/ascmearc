//! Shape light (`shape.wgsl`, #2293) on a real device: a bar of white ink two pixels wide in the
//! second of four wall cells of four pixels, lit flat cell by cell (each wall takes its own
//! light) and brighter to the left, so the light falls on the bar from its left.

use super::tests::{frame, linear};
use super::*;
use crate::frontend::{
    Atlas, Bitmap, Cells, GLYPH_CRISP, GLYPH_SHAPED, GlyphVertex, Light, LightGrid, TILTED_ALPHA,
    light_sides, light_sides_at,
};

const SIZE: [u32; 2] = [16, 4];
const WHITE: [u8; 4] = [255, 255, 255, 255];
const BLACK: [u8; 4] = [0, 0, 0, 255];
const LEAN: f32 = 0.5;
const TILT: f32 = 0.6;
/// Each column of light texels' level (the margin included): brighter to the bar's left.
const FROM_LEFT: [f32; 6] = [1.0, 1.0, 0.8, 0.4, 0.2, 0.2];

/// Slot 1: ink in its columns 1 and 2; its distance field a byte a column (outside 0.5, inside
/// 0.875). Slot 0 far from any ink.
fn bar(ink: u8, edge: u8) -> Bitmap {
    Bitmap {
        size: [8, 4],
        pixels: [0, 0, 0, 0, edge, ink, ink, edge].repeat(4),
    }
}

/// The light grid: walls, lit, each column of texels (margin included) at its level.
fn grid(levels: [f32; 6]) -> LightGrid {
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

/// The four cells, black on black but for the bar in the second (`inked`), white, an object's
/// (`object`: marked [`TILTED_ALPHA`]) or a surface's; shape light at `tilt`.
fn map(inked: bool, object: bool, tilt: f32) -> Frame {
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
    p.shape_lean = LEAN;
    p.shape_tilt = tilt;
    p.shape_face_band = 0.0;
    p.shape_face_fall = 1.0;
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
        if object {
            cells.fg[7] = TILTED_ALPHA;
        }
    }
    frame.map.cells = Some(cells);
    frame.light = Some(Light::Grid(grid(FROM_LEFT)));
    let g = &mut frame.glyphs.params;
    g.clip_max = [16.0, 4.0];
    g.cell_size = [4.0; 2];
    g.sdf_cell = [4.0; 2];
    g.sdf_scale = 1.0;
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

/// The tilt lights an object's half toward the light more and its far half less: the bar's far
/// column darker with it than without, the near one no darker; off, the two are alike.
#[test]
fn the_tilt_lights_the_half_toward_the_light() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let [near, far] = bar_red(&drawn(&gpu, &map(true, true, TILT)));
    let [plain, other] = bar_red(&drawn(&gpu, &map(true, true, 0.0)));
    assert_eq!(plain, other, "off, the light leans nowhere");
    assert!(far < other && near >= plain, "{near} {plain} {far} {other}");
}

/// A surface's glyph that is no wall (opaque but stopping no light, as the scenes' dark cells
/// are; a floor: not marked) takes no tilt, whatever the light: its tiles would each be lit
/// apart, seams and all.
#[test]
fn a_surface_takes_no_tilt() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let surface = |tilt| drawn(&gpu, &map(true, false, tilt));
    assert_eq!(surface(TILT), surface(0.0));
}

/// `grid` with the flags of light texel `[x, y]` set to `flags` (`LIT` 1, `OPAQUE` 2, `BLOCKS`
/// 8).
fn with_flags(mut grid: LightGrid, cells: &[([usize; 2], u8)]) -> LightGrid {
    for &([x, y], flags) in cells {
        grid.flags[(y * 6 + x) * 4] = flags;
    }
    grid
}

/// Light texel `[x, y]` of `grid` set to `rgb`.
fn with_light(mut grid: LightGrid, [x, y]: [usize; 2], rgb: [f32; 3]) -> LightGrid {
    let at = (y * 6 + x) * 16;
    let texel = [rgb[0], rgb[1], rgb[2], 1.0].map(f32::to_ne_bytes).concat();
    grid.light[at..at + 16].copy_from_slice(&texel);
    grid
}

const WALL: u8 = 1 | 2 | 8;

/// The bar's cell as a wall (unmarked, lit, opaque, and stopping light; texel `[2, 1]`), its
/// left neighbour `[1, 1]` with flags `left`, drawn in basic light at `tilt`.
fn wall(gpu: &Gpu, left: u8, tilt: f32) -> Vec<[u8; 4]> {
    let mut frame = map(true, false, tilt);
    let grid = with_flags(grid(FROM_LEFT), &[([2, 1], WALL), ([1, 1], left)]);
    frame.light = Some(Light::Grid(grid));
    drawn(gpu, &frame)
}

/// In basic light a wall's body is dim: beside walls only (along a wall row, or into the
/// unknown) its ink is drawn as in the dark, darker than its own light draws it, the same on
/// both halves; beside lit open floor, the floor's light falls off from that face, so the ink
/// nearer it is the brighter and both are brighter than the body alone.
#[test]
fn a_wall_is_lit_on_its_faces_to_open_space_only() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let [shut_left, shut_right] = bar_red(&wall(&gpu, WALL, TILT));
    let [plain, other] = bar_red(&wall(&gpu, WALL, 0.0));
    assert_eq!(shut_left, shut_right, "no open side, no face");
    assert!(shut_left < plain && plain == other, "{shut_left} {plain}");
    let [near, far] = bar_red(&wall(&gpu, 1, TILT));
    assert!(near > far && far > shut_right, "{near} {far} {shut_right}");
    // An open cell out of sight (not lit) is no face.
    assert_eq!(wall(&gpu, 0, TILT), wall(&gpu, WALL, TILT));
}

/// A wall between two open cells lit in different colours shows each one's colour on its own
/// half only: the light on one side does not show through on the other.
#[test]
fn a_wall_shows_each_side_its_own_light() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let mut frame = map(true, false, TILT);
    let grid = with_flags(grid(FROM_LEFT), &[([2, 1], WALL), ([1, 1], 1), ([3, 1], 1)]);
    let grid = with_light(grid, [1, 1], [1.0, 0.0, 0.0]);
    let grid = with_light(grid, [3, 1], [0.0, 0.0, 1.0]);
    frame.light = Some(Light::Grid(grid));
    let picture = drawn(&gpu, &frame);
    let [left, right] = [5, 6].map(|x| picture[16 + x]);
    assert!(
        left[0] > left[2] && right[2] > right[0],
        "{left:?} {right:?}"
    );
}

/// Between two lights alike, both outer halves are brighter and neither darker: each half is lit
/// by its own side.
#[test]
fn between_two_lights_both_halves_are_brighter() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let between = |tilt| {
        let mut frame = map(true, true, tilt);
        frame.light = Some(Light::Grid(grid([1.0, 1.0, 0.5, 1.0, 1.0, 1.0])));
        bar_red(&drawn(&gpu, &frame))
    };
    let [left, right] = between(TILT);
    let [plain_left, plain_right] = between(0.0);
    assert_eq!(plain_left, plain_right);
    assert!(
        left > plain_left && right > plain_right,
        "{left} {right} {plain_left}"
    );
}

/// In even light nothing changes, whatever the tilt.
#[test]
fn in_even_light_shape_light_changes_nothing() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let even = |tilt: f32| {
        let mut frame = map(true, true, tilt);
        frame.light = Some(Light::Grid(grid([0.6; 6])));
        drawn(&gpu, &frame)
    };
    assert_eq!(even(TILT), even(0.0));
}

/// A glyph is lit by its shape the same as a free glyph (a creature on the move) as in its
/// cell: the bar drawn by the console, and drawn as a free glyph over an empty cell in the
/// colour the console gives it without shape light, with the sides `light_sides_at` gives at the
/// cell's centre, match within a step.
#[test]
fn a_free_glyph_is_lit_by_its_shape_as_its_cell_would_be() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let in_cell = drawn(&gpu, &map(true, true, TILT));
    let unshaped = drawn(&gpu, &map(true, true, 0.0))[16 + 5];
    let grid = grid(FROM_LEFT);
    let own = |t| light_sides(|t| grid.luma(t), t, LEAN);
    let sides = light_sides_at(own, [2.5, 1.5]);
    assert!(sides[0] > 0.0 && sides[1..] == [0.0; 3], "{sides:?}");
    let mut free = map(false, true, TILT);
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
        sides,
        tilt: [TILT, 0.0],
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

/// Between cells the sides pass smoothly from one cell's to the next; at a cell's centre they
/// are the cell's own, and a cell not lit has none.
#[test]
fn the_sides_between_cells_are_their_sides_weighed() {
    let grid = grid(FROM_LEFT);
    let luma = |t| grid.luma(t);
    let own = |t| light_sides(luma, t, LEAN);
    assert_eq!(light_sides_at(own, [2.5, 1.5]), own([2, 1]));
    let half = light_sides_at(own, [3.0, 1.5]);
    let [a, b] = [own([2, 1]), own([3, 1])];
    for i in 0..4 {
        assert!(
            (half[i] - 0.5 * (a[i] + b[i])).abs() < 1e-6,
            "{half:?} {a:?} {b:?}"
        );
    }
    assert_eq!(own([9, 9]), [0.0; 4]);
    // The bar's cell (texel 2, 0.8) has its brighter neighbour (1.0) on the left only: half the
    // difference over its own light over the share.
    let [left, right, up, down] = own([2, 1]);
    assert!((left - 0.5 * 0.2 / 0.8 / LEAN).abs() < 1e-6, "{left}");
    assert_eq!([right, up, down], [0.0; 3]);
}
