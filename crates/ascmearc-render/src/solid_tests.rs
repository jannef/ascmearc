//! The solid field (`solid.wgsl`, #3418, #3420, #3519) on a real device: the share of the solid
//! about each texel, the air there, and the drop shadows' depth, read back from its target.

use super::solid::SOLID_TEXELS;
use super::test_gpu::shared;
use super::tests::{drawn, frame};
use super::*;
use ascmearc_engine::Solid;

/// The field made from a mask `cols` cells wide, solid where `solid(x, y)`, for cells of 10 × 20
/// pixels: a texel's share, by its texel column and row.
fn field(
    cols: u32,
    rows: u32,
    solid: impl Fn(u32, u32) -> bool,
) -> Option<impl Fn(u32, u32) -> f32> {
    let field = made(cols, rows, solid, |_, _| 0)?;
    Some(move |x, y| field(x, y)[0])
}

/// The field made from a mask `cols` cells wide, solid where `solid(x, y)` and holding `air(x,
/// y)` of air, for cells of 10 × 20 pixels: a texel's share and air, by its texel column and row.
fn made(
    cols: u32,
    rows: u32,
    solid: impl Fn(u32, u32) -> bool,
    air: impl Fn(u32, u32) -> u8,
) -> Option<impl Fn(u32, u32) -> [f32; 4]> {
    let cells = (0..rows).flat_map(|y| (0..cols).map(move |x| (x, y)));
    baked(Solid {
        size: [cols, rows],
        cells: cells.clone().map(|(x, y)| u8::from(solid(x, y))).collect(),
        air: cells.map(|(x, y)| air(x, y)).collect(),
        ..Solid::default()
    })
}

/// The field made from `solid`, for cells of 10 × 20 pixels: a texel's channels, by its texel
/// column and row.
fn baked(solid: Solid) -> Option<impl Fn(u32, u32) -> [f32; 4]> {
    let gpu = shared()?;
    let cols = solid.size[0];
    let mut renderer = Renderer::new(&gpu, OFFSCREEN_FORMAT);
    let mut frame = frame();
    frame.map.params.cell_size = [10.0, 20.0];
    frame.solid = Some(solid);
    renderer.take(&mut frame);
    drawn(&gpu, &mut renderer, [4, 4]);
    let texels = renderer.solid.field.read(&gpu);
    let width = cols * SOLID_TEXELS;
    Some(move |x: u32, y: u32| {
        let at = 4 * (y * width + x) as usize;
        [0, 1, 2, 3].map(|i| f32::from(texels[at + i]) / 255.0)
    })
}

/// The middle texel of cell (x, y)'s first texel column.
fn left_edge(x: u32, y: u32) -> (u32, u32) {
    (x * SOLID_TEXELS, y * SOLID_TEXELS + SOLID_TEXELS / 2)
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn beside_a_wall_the_share_is_about_a_half_and_fades_within_a_cell() {
    // Solid west of column 3, every row.
    let Some(share) = field(8, 5, |x, _| x < 3) else {
        return;
    };
    let (x, y) = left_edge(3, 2);
    let (beside, inside) = (share(x, y), share(x - 1, y));
    assert!(
        (0.35..0.5).contains(&beside),
        "just out of the wall: {beside}"
    );
    assert!((0.5..0.65).contains(&inside), "just in the wall: {inside}");
    let (x, y) = left_edge(4, 2);
    assert!(share(x, y) < 0.01, "a cell out: {}", share(x, y));
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_corner_shuts_in_more_than_a_straight_wall() {
    // Solid west of column 3 and north of row 1: a room's inner corner at (3, 1).
    let Some(share) = field(8, 6, |x, y| x < 3 || y < 1) else {
        return;
    };
    let corner = share(3 * SOLID_TEXELS, SOLID_TEXELS);
    let (x, y) = left_edge(3, 4);
    let side = share(x, y);
    assert!(corner > side + 0.15, "corner {corner}, side {side}");
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn the_air_is_soft_across_cells_keeps_to_a_walls_face_and_stops_there() {
    // Thick air on columns 1 to 3, a wall on column 4, open floor on either side.
    let cloud = |x: u32, _| if (1..4).contains(&x) { 255 } else { 0 };
    let Some(field) = made(9, 5, |x, _| x == 4, cloud) else {
        return;
    };
    let air = |(x, y): (u32, u32)| field(x, y)[1];
    // Soft across the cloud's open edge: about half there, falling off across it.
    let (x, y) = left_edge(1, 2);
    let edge = air((x, y));
    assert!((0.3..0.7).contains(&edge), "at the cloud's edge: {edge}");
    assert!(
        air((x + 2, y)) > edge && edge > air((x - 2, y)),
        "it falls off"
    );
    // At the wall's face it keeps its density, and behind the wall there is none.
    let (x, y) = left_edge(4, 2);
    assert!(air((x - 1, y)) > 0.95, "at the face: {}", air((x - 1, y)));
    let behind = air(left_edge(5, 2));
    assert!(behind < 1.0 / 255.0, "behind the wall: {behind}");
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn the_air_never_slips_between_two_walls_that_meet_at_a_corner() {
    // A diagonal wall (x + y == 4), thick air beyond it, clear air before it: the two sides
    // touch only at the walls' corners.
    let wall = |x: u32, y: u32| x + y == 4;
    let Some(field) = made(8, 8, wall, |x, y| if x + y > 4 { 255 } else { 0 }) else {
        return;
    };
    // The texels of cell (2, 1) next to its corner with the air's cell (3, 2).
    let last = SOLID_TEXELS - 1;
    let near = field(2 * SOLID_TEXELS + last, SOLID_TEXELS + last)[1];
    assert!(near < 2.0 / 255.0, "at the corner, before the wall: {near}");
}

/// An open mask of 7 × 5 cells with one byte set at cell (3, 2): a thing standing there
/// (`creature` None), or a creature drawn at that byte's place.
fn one_standing(creature: Option<u8>) -> Option<impl Fn(u32, u32) -> f32> {
    let one = |byte| (0..35).map(|i| if i == 17 { byte } else { 0 }).collect();
    let field = baked(Solid {
        size: [7, 5],
        cells: vec![0; 35],
        stands: creature.map_or_else(|| one(1), |_| Vec::new()),
        creatures: creature.map_or_else(Vec::new, one),
        ..Solid::default()
    })?;
    Some(move |x, y| field(x, y)[2])
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_thing_standing_shades_the_floor_under_it_and_little_a_cell_off() {
    let Some(drop) = one_standing(None) else {
        return;
    };
    let middle = SOLID_TEXELS / 2;
    let (x, y) = (3 * SOLID_TEXELS + middle, 2 * SOLID_TEXELS + middle);
    let under = drop(x, y);
    assert!(under > 0.8, "under it: {under}");
    let beside = drop(4 * SOLID_TEXELS, y);
    assert!(
        beside > 0.02 && beside < under / 2.0,
        "at its edge: {beside}"
    );
    let off = drop(5 * SOLID_TEXELS + middle, y);
    assert!(off < 0.01, "a cell off: {off}");
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_creatures_shadow_is_where_its_glyph_is_drawn() {
    // Drawn seven sixteenths of a cell east of its cell's middle (`creature_byte`).
    let Some(drop) = one_standing(Some(ascmearc_engine::creature_byte([7.0 / 16.0, 0.0]))) else {
        return;
    };
    let y = 2 * SOLID_TEXELS + SOLID_TEXELS / 2;
    let (west, east) = (drop(3 * SOLID_TEXELS + 1, y), drop(4 * SOLID_TEXELS + 1, y));
    assert!(east > west + 0.3, "east of its cell {east}, west {west}");
}

/// A lit row of four cells of 10 pixels, plain white grounds without ink, solid where `solid(x)`,
/// with the corner shadows on: its middle row of pixels, the red of each, as drawn.
fn edged_row(solid: impl Fn(u32) -> bool) -> Option<Vec<u8>> {
    use super::tests::{LightGrid, TestLight, fresh};
    use ascmearc_engine::{Atlas, Bitmap, Cells, SOLID_MARGIN};
    let gpu = shared()?;
    let mut frame = frame();
    // Slots as big as the cells, both empty: no ink is read past a slot's edge.
    let empty = Bitmap {
        size: [20, 10],
        pixels: vec![0; 200],
    };
    frame.atlas = Some(Atlas {
        crisp: empty.clone(),
        smooth: empty.clone(),
        sdf: empty,
        chars: Vec::new(),
    });
    frame.map.params.cell_size = [10.0; 2];
    frame.map.params.grid_size = [4, 1];
    frame.map.params.clip_max = [40.0, 10.0];
    frame.map.params.occlusion = 0.9;
    frame.map.cells = Some(Cells {
        size: [4, 1],
        glyphs: vec![0; 16],
        fg: [0, 0, 0, 255].repeat(4),
        bg: [255; 4].repeat(4),
        anims: vec![0; 16],
        shiny: Vec::new(),
        snow: Vec::new(),
    });
    TestLight::Grid(LightGrid {
        size: [6, 3],
        light: [0.2, 0.2, 0.2, 1.0f32]
            .map(f32::to_ne_bytes)
            .concat()
            .repeat(18),
        flags: [1, 128, 0, 0].repeat(18),
    })
    .put(&mut frame);
    let m = SOLID_MARGIN;
    let size = [4 + 2 * m, 1 + 2 * m];
    let cells = (0..size[1]).flat_map(|y| (0..size[0]).map(move |x| (x, y)));
    frame.solid = Some(Solid {
        size,
        cells: cells
            .map(|(x, y)| u8::from(y == m && x >= m && x < 4 + m && solid(x - m)))
            .collect(),
        ..Solid::default()
    });
    let picture = fresh(&gpu, &frame, [40, 10]);
    Some(picture[5 * 40..6 * 40].iter().map(|p| p[0]).collect())
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_walls_edge_is_drawn_inside_it_along_its_open_side() {
    // A wall of two cells, open floor east of it.
    let Some(row) = edged_row(|x| x < 2) else {
        return;
    };
    // The wall's second cell, pixels 10 to 19: darker on its very edge, lighter just within,
    // as it was in its middle and on its far side.
    let (middle, rim, edge) = (row[14], row[18], row[19]);
    assert!(row[10..16].iter().all(|&p| p == middle), "{row:?}");
    assert!(rim > middle + 20, "rim {rim}, middle {middle}");
    assert!(edge < rim, "edge {edge}, rim {rim}");
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_lone_solid_cell_takes_no_edge() {
    let Some(row) = edged_row(|x| x == 1) else {
        return;
    };
    assert!(row[10..20].iter().all(|&p| p == row[10]), "{row:?}");
}
