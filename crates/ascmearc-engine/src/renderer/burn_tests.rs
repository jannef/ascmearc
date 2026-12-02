//! The map console's burn mask (`burn.wgsl`, `Frame::burn`; #2400, #2421) on a real device: the
//! console of `tests.rs` (two by two cells of two pixels: red ink top left, a green background
//! top right, black below) burnt away pixel by pixel to blue, each pixel at its own stage.

use super::tests::frame;
use super::*;
use crate::frontend::{BURN_TINTS, Burn, BurnField, BurnParams};

const SIZE: [u32; 2] = [4, 4];
const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const BLACK: [u8; 4] = [0, 0, 0, 255];

/// The console's frame burnt by a field of `size` texels of `texel` pixels from the window's
/// corner, each catching at its moment in `at` (row-major) and crumbling away to blue over
/// `ash` seconds from it, at `time`; no other stage.
fn burning(size: [u32; 2], texel: [f32; 2], at: &[f32], time: f32, ash: f32) -> Frame {
    let mut frame = frame();
    frame.burn = Burn {
        params: BurnParams {
            on: true,
            origin: [0.0; 2],
            texel,
            time,
            ash,
            grain: 1.0,
            ..BurnParams::default()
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

/// Whether each pixel shows blue at `time` and its moment `at`, with the ash or the front's
/// noise of `ash` and `fray` seconds.
fn blue(gpu: &Gpu, time: f32, ash: f32, fray: f32) -> Vec<bool> {
    let mut frame = burning([1, 1], [4.0; 2], &[1.0], time, ash);
    frame.burn.params.fray = fray;
    picture(gpu, &[frame]).iter().map(|&p| p == BLUE).collect()
}

/// The ash crumbles each pixel at its own moment within `ash` seconds, the front's noise puts
/// each pixel's moment off by up to `fray` either way: none has gone before the first, all
/// have after the last, and in between some have and some have not, those gone only more as
/// the time goes on.
#[test]
fn the_edge_is_ragged_within_the_time_it_is_given() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    for (ash, fray, from, to) in [(2.0, 0.0, 1.0, 3.0), (0.0, 1.0, 0.0, 2.0)] {
        let burnt = |time: f32| blue(&gpu, time, ash, fray);
        assert!(!burnt(from - 0.01).contains(&true), "{ash} {fray}");
        assert!(!burnt(to).contains(&false), "{ash} {fray}");
        let mut last = burnt(from);
        let mut mixed = false;
        for step in 1..=10 {
            let now = burnt(from + (to - from) * step as f32 / 10.0);
            assert!(
                last.iter().zip(&now).all(|(&was, &is)| !was || is),
                "{ash} {fray}: {step}"
            );
            mixed |= now.contains(&true) && now.contains(&false);
            last = now;
        }
        assert!(mixed, "{ash} {fray}: every pixel burnt at once");
    }
}

/// A linear value as the target's sRGB byte.
fn srgb(v: f32) -> u8 {
    let s = if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    };
    (s.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// Whether two pictures are the same within one step of each channel.
fn near(a: &[[u8; 4]], b: &[[u8; 4]]) -> bool {
    a.len() == b.len()
        && (a.iter().zip(b)).all(|(p, q)| p.iter().zip(q).all(|(&x, &y)| x.abs_diff(y) <= 1))
}

/// The console burnt by one texel over it, catching at 10, through every stage: two seconds
/// of scorching (from white to half grey, the heat green), a second of flames, a second of
/// char, and then blue.
fn staged(time: f32) -> Frame {
    let mut frame = burning([1, 1], [4.0; 2], &[10.0], time, 0.0);
    let mut tints = [[0.0; 3]; BURN_TINTS];
    tints[0] = [1.0; 3];
    tints[1] = [0.5; 3];
    frame.burn.params = BurnParams {
        scorch: 2.0,
        flame: 1.0,
        cooling: 1.0,
        tints,
        tint_count: 2,
        heat: [0.0, 0.5, 0.0],
        charcoal: [0.2, 0.0, 0.0],
        glow: [0.0, 0.2, 0.0],
        embers: 0.5,
        ..frame.burn.params
    };
    frame
}

#[test]
fn each_stage_in_turn_scorching_flames_char_and_what_is_left() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let at = |time: f32| picture(&gpu, &[staged(time)]);
    assert_eq!(at(7.9), WHOLE);
    // Half way through the scorching: the cells' colours at 0.75, the glyph's coverage 0.55.
    let tinted = |t: f32, heat: f32, ink: f32| -> Vec<[u8; 4]> {
        let red = [srgb(t * ink), 0, 0, 255];
        let green = [0, srgb(t + heat), 0, 255];
        [red, red, green, green, red, red, green, green]
            .into_iter()
            .chain([BLACK; 8])
            .collect()
    };
    let half = at(9.0);
    assert!(near(&half, &tinted(0.75, 0.0, 0.55)), "{half:?}");
    // Near the front (0.95 through): the heat in the last quarter, (0.8)² of it.
    let front = at(9.9);
    assert!(near(&front, &tinted(0.525, 0.32, 0.145)), "{front:?}");
    // Burning, half way: the char and three quarters of the glow; charring, half way: a
    // quarter of it; then blue.
    let flat = |rgb: [f32; 3]| [[srgb(rgb[0]), srgb(rgb[1]), srgb(rgb[2]), 255]; 16];
    assert!(near(&at(10.5), &flat([0.2, 0.15, 0.0])));
    assert!(near(&at(11.5), &flat([0.2, 0.05, 0.0])));
    assert_eq!(at(12.0), [BLUE; 16]);
}

/// Two texels a cell wide catching at 0 and 4, a second of scorching and two of flames: at 2.5
/// the pixels' moments of 0, 1, 3, and 4 put them at four stages (gone, burning, scorching, and
/// not yet), two within the right-hand cell.
#[test]
fn each_pixel_picks_its_own_stage_finer_than_a_cell() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let mut frame = burning([2, 1], [2.0, 4.0], &[0.0, 4.0], 2.5, 0.0);
    let mut tints = [[0.0; 3]; BURN_TINTS];
    tints[0] = [0.5; 3];
    frame.burn.params = BurnParams {
        scorch: 1.0,
        flame: 2.0,
        tints,
        tint_count: 1,
        charcoal: [0.2, 0.0, 0.0],
        ..frame.burn.params
    };
    let row = picture(&gpu, &[frame])[..4].to_vec();
    let half = [0, srgb(0.5), 0, 255];
    let char = [srgb(0.2), 0, 0, 255];
    assert!(near(&row, &[BLUE, char, half, GREEN]), "{row:?}");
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
