//! The shadows the glyphs cast (#3600, `sky_shadow.wgsl`) on a real device: shaped by the
//! caster's ink (or its hull), not by its cell.

use super::test_gpu::shared;
use super::tests::{LightGrid, TestLight, frame, fresh};
use ascmearc_engine::{
    Atlas, Bitmap, CAST_DROP, CAST_HULL, Cells, CreatureShadows, LightCells, SOLID_MARGIN,
    SkyShadow, Solid,
};
use std::f32::consts::FRAC_1_SQRT_2;

/// Cells of 10 × 10 pixels, three columns by four rows.
const CELL: u32 = 10;
const COLS: u32 = 3;
const ROWS: u32 = 4;
/// The caster's cell, the bottom row's middle.
const BOTTOM: [u32; 2] = [1, ROWS - 1];

/// A slot of `CELL` pixels inked where `ink(x, y)`.
fn slot(ink: impl Fn(u32, u32) -> bool) -> Vec<u8> {
    (0..CELL * CELL)
        .map(|i| if ink(i % CELL, i / CELL) { 255 } else { 0 })
        .collect()
}

/// The distance field of a slot inked where `ink` is (`Atlas::sdf`'s encoding): the edge at
/// `SDF_EDGE`, falling by 255 a slot width out from it (`SDF_RANGE` 1), rising as far in.
fn field(ink: &[u8]) -> Vec<u8> {
    let inked = |i: usize| ink[i] > 127;
    let at = |i: usize| ((i as u32 % CELL) as f32, (i as u32 / CELL) as f32);
    (0..ink.len())
        .map(|i| {
            let (x, y) = at(i);
            // To the nearest pixel on the edge's other side, less half a pixel.
            let across = (0..ink.len())
                .filter(|&j| inked(j) != inked(i))
                .map(|j| {
                    let (u, v) = at(j);
                    ((u - x).powi(2) + (v - y).powi(2)).sqrt() - 0.5
                })
                .fold(CELL as f32, f32::min);
            let signed = if inked(i) { -across } else { across };
            let per_pixel = 255.0 / CELL as f32;
            (0.75 * 255.0 - signed * per_pixel).clamp(0.0, 255.0) as u8
        })
        .collect()
}

/// An atlas of two slots side by side, the blank one and `glyph`, with `hull` as its hulls.
fn bitmap(glyph: &[u8]) -> Bitmap {
    let blank = vec![0; glyph.len()];
    let pixels = (0..CELL as usize)
        .flat_map(|y| {
            let row = y * CELL as usize..(y + 1) * CELL as usize;
            [&blank[row.clone()], &glyph[row]].concat()
        })
        .collect();
    Bitmap {
        size: [2 * CELL, CELL],
        pixels,
    }
}

/// The map drawn white under a grey light, the glyph `ink` (its hull `hull`) at cell `caster`,
/// casting `casts` (`Solid::casts`), and the sun's light on every cell, its shadow `shadow`
/// cells a cell of height: the red of each pixel, row-major.
fn drawn(
    ink: &[u8],
    hull: &[u8],
    (caster, casts): ([u32; 2], u8),
    shadow: [f32; 2],
) -> Option<Vec<u8>> {
    let gpu = shared()?;
    let mut frame = frame();
    let atlas = bitmap(ink);
    frame.atlas = Some(Atlas {
        crisp: atlas.clone(),
        sdf: bitmap(&field(ink)),
        smooth: atlas,
        hull: bitmap(&field(hull)),
        chars: Vec::new(),
    });
    let n = (COLS * ROWS) as usize;
    let caster_index = caster[1] * COLS + caster[0];
    frame.map.params.cell_size = [CELL as f32; 2];
    frame.map.params.grid_size = [COLS, ROWS];
    frame.map.params.clip_max = [(COLS * CELL) as f32, (ROWS * CELL) as f32];
    frame.map.params.atlas_columns = 2;
    frame.map.params.sdf_cell = [CELL as f32; 2];
    frame.map.params.drop = 0.5;
    frame.map.cells = Some(Cells {
        size: [COLS, ROWS],
        glyphs: (0..n as u32)
            .flat_map(|i| [u8::from(i == caster_index), 0, 0, 0])
            .collect(),
        // Ink the colour of the ground: only the shadows show.
        fg: [255; 4].repeat(n),
        bg: [255; 4].repeat(n),
        anims: vec![0; 4 * n],
        shiny: Vec::new(),
        snow: Vec::new(),
    });
    let size = [COLS + 2, ROWS + 2];
    let texels = (size[0] * size[1]) as usize;
    TestLight::Grid(LightGrid {
        size,
        light: [0.2, 0.2, 0.2, 1.0f32]
            .map(f32::to_ne_bytes)
            .concat()
            .repeat(texels),
        flags: [1, 128, 0, 0].repeat(texels),
    })
    .put(&mut frame);
    if let Some(light) = frame.light.as_mut() {
        let cells = light.cells.get_or_insert_with(LightCells::default);
        cells.sky = Some(
            [0.8, 0.8, 0.8, 0.0f32]
                .map(f32::to_ne_bytes)
                .concat()
                .repeat(texels),
        );
    }
    let major = shadow[0].abs().max(shadow[1].abs());
    frame.light_params.sky = SkyShadow {
        step: shadow.map(|v| v / major),
        length: major,
        elevation: 45.0,
        disc: 0.5,
    };
    let m = SOLID_MARGIN;
    let solid = [COLS + 2 * m, ROWS + 2 * m];
    let at = |x: u32, y: u32| (y + m) * solid[0] + x + m;
    let home = at(caster[0], caster[1]);
    // The glyphs' shadows come with the creatures' (`LightTable::casters`).
    frame.light_params.shadows = Some(CreatureShadows::default());
    frame.solid = Some(Solid {
        size: solid,
        cells: vec![0; (solid[0] * solid[1]) as usize],
        casts: (0..solid[0] * solid[1])
            .map(|i| if i == home { casts } else { 0 })
            .collect(),
        ..Solid::default()
    });
    let picture = fresh(&gpu, &frame, [COLS * CELL, ROWS * CELL]);
    Some(picture.iter().map(|p| p[0]).collect())
}

/// The red at pixel `x`, `y` of a picture `drawn` made.
fn red(picture: &[u8], x: u32, y: u32) -> u8 {
    picture[(y * COLS * CELL + x) as usize]
}

/// A bar down the left of its cell; and a `U`, two posts and a foot, whose hull is its box.
fn bar() -> Vec<u8> {
    slot(|x, y| (1..4).contains(&x) && y < 8)
}

fn letter_u() -> Vec<u8> {
    slot(|x, y| y < 8 && ((1..3).contains(&x) || (7..9).contains(&x) || y >= 6))
}

fn its_box() -> Vec<u8> {
    slot(|x, y| (1..9).contains(&x) && y < 8)
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_glyph_casts_its_inks_shape_away_from_the_sun_not_its_cells() {
    // The sun in the south: the bar's shadow runs north, two cells long, down the left of the
    // cells above it only.
    let Some(picture) = drawn(&bar(), &bar(), (BOTTOM, 4), [0.0, -2.0]) else {
        return;
    };
    // The middle of the cell north of it: under the bar's shadow, and beside it.
    let (shaded, lit) = (red(&picture, 12, 25), red(&picture, 17, 25));
    assert!(shaded + 40 < lit, "shaded {shaded}, beside {lit}");
    // Beside the shadow the light is as far from any caster.
    assert!(lit.abs_diff(red(&picture, 5, 25)) <= 2, "{lit}");
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_hull_casts_a_solid_shadow_where_the_ink_is_hollow() {
    // The sun in the north: the `U`'s footprint swept south leaves the hollow above its foot in
    // the light, unless its hull casts.
    let top = [1, 0];
    let Some(ink) = drawn(&letter_u(), &its_box(), (top, 4), [0.0, 2.0]) else {
        return;
    };
    let Some(hull) = drawn(&letter_u(), &its_box(), (top, 4 | CAST_HULL), [0.0, 2.0]) else {
        return;
    };
    let (open, filled) = (red(&ink, 15, 3), red(&hull, 15, 3));
    assert!(filled + 40 < open, "the hollow {open}, filled {filled}");
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_drop_shadow_lies_under_the_glyphs_ink() {
    // No sky's shadow: a drop shadow alone, just below the bar's foot.
    let Some(picture) = drawn(&bar(), &bar(), (BOTTOM, CAST_DROP), [0.0, -2.0]) else {
        return;
    };
    let (under, beside) = (red(&picture, 12, 39), red(&picture, 17, 39));
    assert!(
        under + 20 < beside,
        "under the bar {under}, beside {beside}"
    );
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_shadow_cast_aslant_has_no_gaps() {
    // The sun in the south-west at 45°: a block's shadow runs up and right from the bottom left
    // cell, over cells it crosses only at their corners. A sample of every cell it lies on finds
    // it, unbroken (#3600's review: half-cell gaps across it).
    let block = slot(|_, y| y < 8);
    let Some(picture) = drawn(&block, &block, ([0, ROWS - 1], 4), [1.5, -1.5]) else {
        return;
    };
    let lit = red(&picture, 25, 5);
    let foot = [0.5, ROWS as f32 - 0.2];
    for k in 0..24 {
        for across in [-0.3, -0.15, 0.0, 0.15, 0.3] {
            // Along the shadow to near its tip, off the caster's own cell.
            let along = 0.5 + 1.4 * k as f32 / 23.0;
            let x = foot[0] + (along + across) * FRAC_1_SQRT_2;
            let y = foot[1] - (along - across) * FRAC_1_SQRT_2;
            if x < 1.0 && y >= ROWS as f32 - 1.0 {
                continue;
            }
            let shade = red(&picture, (x * CELL as f32) as u32, (y * CELL as f32) as u32);
            assert!(
                u16::from(shade) + 30 < u16::from(lit),
                "{along:.2} along, {across} across: {shade}, lit {lit}"
            );
        }
    }
}
