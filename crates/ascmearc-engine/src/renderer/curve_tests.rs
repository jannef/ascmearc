//! A free glyph on a curve (`anim.wgsl`, #2543) on a real device: the vertex shader moves and
//! scales it from the frame's visual time, and it draws exactly as the glyph placed there by
//! hand. The frame is `tests::frame`'s: four by four pixels, cells of two, atlas slot 1 all ink.

use super::tests::{frame, fresh};
use super::*;
use crate::frontend::{CURVE_PULSE, CURVE_WAVE, GLYPH_CRISP, GlyphInstance};

const SIZE: [u32; 2] = [4, 4];

/// White ink over the rectangle `min`..`max`, with `flags` and `curve`.
fn ink(min: [f32; 2], max: [f32; 2], flags: u32, curve: [u32; 4]) -> GlyphInstance {
    GlyphInstance {
        min,
        max,
        turn: [1.0, 0.0],
        color: [1.0; 4],
        glyph: [1, flags, 0, 0],
        curve,
        ..GlyphInstance::default()
    }
}

/// The picture of `glyph` at visual time `time`.
fn drawn(gpu: &Gpu, glyph: GlyphInstance, time: f32) -> Vec<[u8; 4]> {
    let mut frame = frame();
    frame.map.params.time = time;
    frame.glyphs.instances = Some(vec![glyph]);
    fresh(gpu, &frame, SIZE)
}

/// A curve: its kind, rate, amount, and phase.
fn curve(kind: u32, rate: f32, amount: f32, phase: f32) -> [u32; 4] {
    [kind, rate.to_bits(), amount.to_bits(), phase.to_bits()]
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_pulse_grows_the_glyph_on_its_beat_and_rests_crisp() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    // The middle cell's glyph, pulsing at 60 beats a minute to twice its size.
    let pulsing = ink(
        [1.0; 2],
        [3.0; 2],
        GLYPH_CRISP,
        curve(CURVE_PULSE, 60.0, 1.0, 0.0),
    );
    // At the lub (0.1 of a beat) it is twice its size about its centre, drawn smooth.
    let grown = ink([0.0; 2], [4.0; 2], 0, [0; 4]);
    assert_eq!(drawn(&gpu, pulsing, 0.1), drawn(&gpu, grown, 0.1));
    // At rest (after the dub) it is its cell, crisp, as a glyph on no curve.
    let still = ink([1.0; 2], [3.0; 2], GLYPH_CRISP, [0; 4]);
    let rest = drawn(&gpu, pulsing, 0.7);
    assert_eq!(rest, drawn(&gpu, still, 0.7));
    assert_ne!(rest, drawn(&gpu, grown, 0.1));
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_wave_moves_the_glyph_along_its_bob() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    // A quarter of the way through a wave of half a cell: at the bottom of its bob, a cell's
    // half (one pixel) down, and as good as centred sideways.
    let waving = ink(
        [0.0; 2],
        [2.0; 2],
        GLYPH_CRISP,
        curve(CURVE_WAVE, 1.0, 0.5, 0.0),
    );
    let moved = ink([0.0, 1.0], [2.0, 3.0], 0, [0; 4]);
    let bottom = drawn(&gpu, waving, 0.25);
    assert_eq!(bottom, drawn(&gpu, moved, 0.25));
    // Half a cycle on, the top of its bob: a pixel up, off the screen's top edge.
    let up = ink([0.0, -1.0], [2.0, 1.0], 0, [0; 4]);
    assert_eq!(drawn(&gpu, waving, 0.75), drawn(&gpu, up, 0.75));
    assert_ne!(bottom, drawn(&gpu, up, 0.75));
}
