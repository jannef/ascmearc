//! A free glyph's look (#2587) on a real device: the vertex shader makes its colours and its
//! glyph from its row of the looks and the frame's visual time, and it draws exactly as the
//! glyph made so by hand. The frame is `tests::frame`'s: four by four pixels, cells of two,
//! atlas slot 0 blank and slot 1 all ink.

use super::tests::{frame, fresh};
use super::*;
use crate::frontend::{
    GLYPH_BREATH, GLYPH_CRISP, GLYPH_CYCLE, GLYPH_SHIMMER, GlyphInstance, GlyphLook,
};

const SIZE: [u32; 2] = [4, 4];

/// The middle cell's glyph in slot `slot`, coloured `rgb`, with `flags` and its look in row
/// `row`.
fn ink(slot: u32, rgb: [f32; 3], flags: u32, row: u32) -> GlyphInstance {
    let [r, g, b] = rgb;
    GlyphInstance {
        min: [1.0; 2],
        max: [3.0; 2],
        turn: [1.0, 0.0],
        color: [r, g, b, 1.0],
        glyph: [slot, GLYPH_CRISP | flags, row << 8, 0],
        ..GlyphInstance::default()
    }
}

/// The picture of `glyph` with `looks` at visual time `time`.
fn drawn(gpu: &Gpu, glyph: GlyphInstance, looks: &[GlyphLook], time: f32) -> Vec<[u8; 4]> {
    let mut frame = frame();
    frame.map.params.time = time;
    frame.glyphs.instances = Some(vec![glyph]);
    frame.glyphs.looks = Some(looks.to_vec());
    fresh(gpu, &frame, SIZE)
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_breath_goes_to_its_far_colour_and_back() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    // A breath from dark red to bright blue, in the second row (the first is another's).
    let row = GlyphLook {
        far: [[0.0, 0.0, 0.8]; 4],
        ..GlyphLook::default()
    };
    let breathing = ink(1, [0.4, 0.0, 0.0], GLYPH_BREATH, 1);
    let looks = [GlyphLook::default(), row];
    let plain = |rgb, time| drawn(&gpu, ink(1, rgb, 0, 0), &[], time);
    // At the start of a breath its own colour, halfway through the far one.
    let near = drawn(&gpu, breathing, &looks, 0.0);
    assert_eq!(near, plain([0.4, 0.0, 0.0], 0.0));
    let far = drawn(&gpu, breathing, &looks, 3.0);
    assert_eq!(far, plain([0.0, 0.0, 0.8], 3.0));
    // A quarter through, halfway between them in linear light.
    assert_eq!(
        drawn(&gpu, breathing, &looks, 1.5),
        plain([0.2, 0.0, 0.4], 1.5)
    );
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_shimmer_moves_toward_its_tint_and_a_cycle_shows_its_frame() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let plain = |slot, rgb, time| drawn(&gpu, ink(slot, rgb, 0, 0), &[], time);
    // A shimmer to green once a second: all the way there at half a second.
    let row = GlyphLook {
        tint: [0.0, 0.6, 0.0],
        rate: 1.0,
        ..GlyphLook::default()
    };
    let shimmering = ink(1, [0.6, 0.0, 0.0], GLYPH_SHIMMER, 0);
    let there = drawn(&gpu, shimmering, &[row], 0.5);
    assert_eq!(there, plain(1, [0.0, 0.6, 0.0], 0.5));
    assert_eq!(
        drawn(&gpu, shimmering, &[row], 0.0),
        plain(1, [0.6, 0.0, 0.0], 0.0)
    );
    // A cycle of the blank slot and the inked one, two frames a second: blank, then inked.
    let row = GlyphLook {
        frames: [1 << 16, 0, 0, 0],
        rate: 2.0,
        count: 2,
        ..GlyphLook::default()
    };
    let cycling = ink(1, [1.0; 3], GLYPH_CYCLE, 0);
    let blank = drawn(&gpu, cycling, &[row], 0.25);
    assert_eq!(blank, plain(0, [1.0; 3], 0.25));
    let inked = drawn(&gpu, cycling, &[row], 0.75);
    assert_eq!(inked, plain(1, [1.0; 3], 0.75));
    assert_ne!(blank, inked);
}
