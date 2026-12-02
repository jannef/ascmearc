//! The map console's burn mask (`burn.wgsl`, `Frame::burn`; #2400) on a real device: the
//! console of `tests.rs` (two by two cells of two pixels: red ink top left, a green background
//! top right, black below) burnt away pixel by pixel to blue.

use super::tests::frame;
use super::*;
use crate::frontend::{Burn, BurnField, BurnParams};

const SIZE: [u32; 2] = [4, 4];
const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const BLACK: [u8; 4] = [0, 0, 0, 255];

/// The console's frame burnt by a field of `size` texels of `texel` pixels from the window's
/// corner, each burning at its moment in `at` (row-major) to blue, at `time`.
fn burning(size: [u32; 2], texel: [f32; 2], at: &[f32], time: f32, ragged: f32) -> Frame {
    let mut frame = frame();
    frame.burn = Burn {
        params: BurnParams {
            on: true,
            origin: [0.0; 2],
            texel,
            time,
            ragged,
            grain: 1.0,
        },
        field: Some(BurnField::new(
            size,
            at.iter().map(|&t| ([0.0, 0.0, 1.0], t)),
        )),
    };
    frame
}

/// The picture of the last of `frames`, row by row.
fn picture(gpu: &Gpu, frames: &[Frame]) -> Vec<[u8; 4]> {
    let mut renderer = Renderer::new(gpu, OFFSCREEN_FORMAT);
    for frame in frames {
        renderer.take(&mut frame.clone());
    }
    let target = Offscreen::new(gpu, SIZE);
    renderer.draw(target.view(), SIZE);
    let pixels = target.read(gpu).unwrap();
    pixels.as_chunks::<4>().0.to_vec()
}

/// The console as it is, unburnt, by rows.
const WHOLE: [[u8; 4]; 16] = [
    RED, RED, GREEN, GREEN, RED, RED, GREEN, GREEN, BLACK, BLACK, BLACK, BLACK, BLACK, BLACK,
    BLACK, BLACK,
];

#[test]
fn off_or_before_its_moment_the_map_is_drawn_whole() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    assert_eq!(picture(&gpu, &[frame()]), WHOLE);
    // A field given but the mask off.
    let mut off = burning([1, 1], [4.0; 2], &[0.0], 1.0, 0.0);
    off.burn.params.on = false;
    assert_eq!(picture(&gpu, &[off]), WHOLE);
    // On, before the moment.
    let early = burning([1, 1], [4.0; 2], &[2.0], 1.0, 0.0);
    assert_eq!(picture(&gpu, &[early]), WHOLE);
}

#[test]
fn past_its_moment_the_map_shows_the_fields_colour_glyph_and_all() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let burnt = burning([1, 1], [4.0; 2], &[0.0], 0.0, 0.0);
    assert_eq!(picture(&gpu, &[burnt]), [BLUE; 16]);
    // The field stays until another is given: a later frame with none moves only the time.
    let mut later = burning([1, 1], [4.0; 2], &[2.0], 1.0, 0.0);
    let first = later.clone();
    later.burn.field = None;
    later.burn.params.time = 2.0;
    assert_eq!(picture(&gpu, &[first, later]), [BLUE; 16]);
}

/// Two texels a cell wide side by side, burning at 0 and 4: between their centres the moment
/// runs from 0 to 4, so at 0.5 the front has burnt half of the left cell, pixel by pixel.
#[test]
fn the_front_moves_between_the_texels_finer_than_a_cell() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let at = [0.0, 4.0];
    let row = |time: f32| {
        let picture = picture(&gpu, &[burning([2, 1], [2.0, 4.0], &at, time, 0.0)]);
        picture[..4].to_vec()
    };
    // The pixels' centres are at 0.25, 0.75, 1.25, and 1.75 texels: moments 0, 1, 3, and 4.
    assert_eq!(row(0.5), [BLUE, RED, GREEN, GREEN]);
    assert_eq!(row(1.0), [BLUE, BLUE, GREEN, GREEN]);
    assert_eq!(row(3.5), [BLUE, BLUE, BLUE, GREEN]);
    assert_eq!(row(4.0), [BLUE; 4]);
}

/// The noise puts each pixel off by up to `ragged`: none has burnt before the field's moment,
/// all have once `ragged` has passed, and in between some have and some have not, the burnt
/// ones only more as the time goes on.
#[test]
fn the_edge_is_ragged_within_the_time_it_is_given() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let burnt = |time: f32| -> Vec<bool> {
        let frame = burning([1, 1], [4.0; 2], &[1.0], time, 2.0);
        picture(&gpu, &[frame]).iter().map(|&p| p == BLUE).collect()
    };
    assert!(!burnt(0.99).contains(&true));
    assert!(!burnt(3.0).contains(&false));
    let mut last = burnt(1.0);
    let mut mixed = false;
    for step in 1..=10 {
        let now = burnt(1.0 + 0.2 * step as f32);
        assert!(
            last.iter().zip(&now).all(|(&was, &is)| !was || is),
            "{step}"
        );
        mixed |= now.contains(&true) && now.contains(&false);
        last = now;
    }
    assert!(mixed, "every pixel burnt at once");
}

#[test]
fn only_the_field_burns_and_never_the_ui() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    // A field over the right half alone.
    let mut right = burning([1, 2], [2.0; 2], &[0.0, 0.0], 1.0, 0.0);
    right.burn.params.origin = [2.0, 0.0];
    let picture_ = picture(&gpu, &[right]);
    for (y, row) in picture_.chunks(4).enumerate() {
        assert_eq!(row[..2], WHOLE[y * 4..y * 4 + 2], "row {y}");
        assert_eq!(row[2..], [BLUE; 2], "row {y}");
    }
    // The UI console over it is drawn as it is.
    let mut ui = burning([1, 1], [4.0; 2], &[0.0], 1.0, 0.0);
    ui.ui = ui.map.clone();
    assert_eq!(picture(&gpu, &[ui]), WHOLE);
}
