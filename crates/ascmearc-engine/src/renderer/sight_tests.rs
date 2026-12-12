//! The LOS mask (`sight.wgsl`; #2544, `docs/design/gpu-visual-light.md` §9 slice 2): bloom's
//! halos, a glowing glyph's glow, and the heat haze stop at the edge of the cells in sight (the
//! map's light flags `LIT`, or `MARKED`: seen in the dark by an effect over it), and draw
//! nothing over any other cell. Drawn on the shared device, so `#[ignore]`d (`test_gpu.rs`).

use super::tests::{BLACK, WHITE, at, frame, glyph, picture};
use crate::frontend::{Light, LightGrid};

/// The flags of a cell in sight and of one seen in the dark by an effect (`sight.wgsl`).
const LIT: u8 = 1;
const MARKED: u8 = 32;

/// Light of 1 on the two by two cells of [`frame`]'s map, each with its flags (`cells[y][x]`),
/// the margin about them out of sight.
fn sight(cells: [[u8; 2]; 2]) -> Light {
    let flags = (0..4)
        .flat_map(|y| (0..4).map(move |x| (x, y)))
        .flat_map(|(x, y): (usize, usize)| {
            let inside = (1..3).contains(&x) && (1..3).contains(&y);
            let f = if inside { cells[y - 1][x - 1] } else { 0 };
            [f, 128, 0, 0]
        })
        .collect();
    Light::Grid(LightGrid {
        size: [4, 4],
        light: [1.0f32; 4].map(f32::to_ne_bytes).concat().repeat(16),
        flags,
    })
}

/// A glyph four times white over the bottom-left cell, bloomed, the bottom-right cell's flags
/// `right` and the rest in sight: its halo reaches the bottom-right cell only when that is in
/// sight or marked.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn bloom_stops_at_the_edge_of_the_cells_in_sight() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let glowing = |right: u8| {
        let mut f = frame();
        f.post.bloom = true;
        f.glyphs.instances = Some(glyph([0.0, 2.0], [4.0, 4.0, 4.0, 1.0]));
        f.light = Some(sight([[LIT, LIT], [LIT, right]]));
        picture(&gpu, &[f])
    };
    assert!(
        at(&glowing(LIT), 2, 3)[0] > 0,
        "{:?}",
        at(&glowing(LIT), 2, 3)
    );
    assert!(at(&glowing(MARKED), 2, 3)[0] > 0);
    let dark = glowing(0);
    for (x, y) in [(2, 2), (2, 3), (3, 2), (3, 3)] {
        assert_eq!(at(&dark, x, y), BLACK, "({x}, {y})");
    }
    // Its own cell, in sight, keeps it.
    assert_eq!(at(&dark, 0, 3), WHITE);
}

/// The map's top-left cell (red ink) glowing by its cell byte: over a cell out of sight it is
/// drawn as it is and blooms nothing into the cell under it, which is in sight.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_glyph_out_of_sight_does_not_glow() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let glowing = |own: u8| {
        let mut f = frame();
        f.post.bloom = true;
        f.map.params.glow_gain = 3.0;
        f.map.cells.as_mut().unwrap().anims[2] = 255;
        f.light = Some(sight([[own, LIT], [LIT, LIT]]));
        picture(&gpu, &[f])
    };
    assert!(at(&glowing(LIT), 0, 2)[0] > 0);
    assert_eq!(at(&glowing(0), 0, 2), BLACK);
}

/// The top-left cell's glyph under heat haze: moved in sight, still out of it (the same picture
/// as with no haze).
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn heat_haze_moves_no_glyph_out_of_sight() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let hazed = |own: u8, haze: u8| {
        let mut f = frame();
        f.map.params.haze_px = 1.0;
        f.map.params.time = 0.3;
        f.map.cells.as_mut().unwrap().anims[3] = haze;
        f.light = Some(sight([[own, LIT], [LIT, LIT]]));
        picture(&gpu, &[f])
    };
    assert_ne!(hazed(LIT, 255), hazed(LIT, 0));
    assert_eq!(hazed(0, 255), hazed(0, 0));
}
