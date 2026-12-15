//! The solid field (`solid.wgsl`, #3418) on a real device: the share of the solid about each
//! texel, read back from its target.

use super::solid::SOLID_TEXELS;
use super::test_gpu::shared;
use super::tests::{drawn, frame};
use super::*;
use crate::frontend::Solid;

/// The field made from a mask `cols` cells wide, solid where `solid(x, y)`, for cells of 10 × 20
/// pixels: a texel's share, by its texel column and row.
fn field(
    cols: u32,
    rows: u32,
    solid: impl Fn(u32, u32) -> bool,
) -> Option<impl Fn(u32, u32) -> f32> {
    let gpu = shared()?;
    let mut renderer = Renderer::new(&gpu, OFFSCREEN_FORMAT);
    let mut frame = frame();
    frame.map.params.cell_size = [10.0, 20.0];
    let cells = (0..rows).flat_map(|y| (0..cols).map(move |x| (x, y)));
    frame.solid = Some(Solid {
        size: [cols, rows],
        cells: cells.map(|(x, y)| u8::from(solid(x, y))).collect(),
    });
    renderer.take(&mut frame);
    drawn(&gpu, &mut renderer, [4, 4]);
    let texels = renderer.solid.field.read(&gpu);
    let width = cols * SOLID_TEXELS;
    Some(move |x: u32, y: u32| f32::from(texels[(y * width + x) as usize]) / 255.0)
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
