//! The kept picture (`picture.wgsl`, `Frame::keep`) on a real device: the console of `tests.rs`
//! (two by two cells of two pixels: red ink top left, a green background top right, black below)
//! kept by one frame, and burnt by the next over a scene all blue.

use super::tests::{drawn, frame, glyph, picture};
use super::*;
use ascmearc_engine::{BurnField, PictureParams};

const SIZE: [u32; 2] = [4, 4];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const BLACK: [u8; 4] = [0, 0, 0, 255];
/// The console as it is, by rows.
const WHOLE: [[u8; 4]; 16] = {
    let (r, g) = ([255, 0, 0, 255], [0, 255, 0, 255]);
    let b = BLACK;
    [r, r, g, g, r, r, g, g, b, b, b, b, b, b, b, b]
};

/// The frame whose picture is kept.
fn keep() -> Frame {
    Frame {
        keep: true,
        ..frame()
    }
}

/// A frame with the picture over a scene all blue: the field a texel for each of `at` side by side,
/// `texel` pixels each, white paper catching then; no turn to paper, no stage.
fn burning(texel: [f32; 2], at: &[f32], time: f32) -> Frame {
    let mut frame = frame();
    let cells = frame.map.cells.as_mut().expect("the console");
    cells.bg = BLUE.repeat(4);
    cells.glyphs = vec![0; 16];
    let size = [at.len() as u32, 1];
    let paper = at.iter().map(|&t| ([1.0; 3], t));
    frame.picture = Some(Picture {
        params: PictureParams {
            texel,
            span: [at.len() as f32, 1.0],
            time,
            paper: [1000.0; 2],
            faint: 1.0,
            tints: [[1.0; 3]; ascmearc_engine::PICTURE_TINTS],
            ..PictureParams::default()
        },
        field: Some(BurnField::paper(size, paper)),
    });
    frame
}

/// `frame` with its picture's parameters changed by `change`.
fn with(mut frame: Frame, change: impl FnOnce(&mut PictureParams)) -> Frame {
    change(&mut frame.picture.as_mut().expect("a picture").params);
    frame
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

/// Whether every pixel is the linear colour `rgb`, within two steps of each channel.
fn all(picture: &[[u8; 4]], rgb: [f32; 3]) -> bool {
    let to = rgb.map(srgb);
    (picture.iter()).all(|p| (0..3).all(|i| p[i].abs_diff(to[i]) <= 2))
}

/// The picture is the scene of the frame that asked for it, drawn or not before the next is
/// taken, whatever that one shows under it.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn the_kept_picture_covers_the_next_frames_scene() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let next = burning([4.0; 2], &[10.0], 0.0);
    assert_eq!(picture(&gpu, &[keep(), next.clone()]), WHOLE);
    let mut renderer = Renderer::new(&gpu, OFFSCREEN_FORMAT);
    renderer.take(&mut keep());
    assert_eq!(drawn(&gpu, &mut renderer, SIZE), WHOLE);
    renderer.take(&mut next.clone());
    assert_eq!(drawn(&gpu, &mut renderer, SIZE), WHOLE);
}

/// The UI is none of the picture, and is drawn over it.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn the_ui_is_not_kept_and_lies_over_the_picture() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let blue = burning([4.0; 2], &[0.0], 0.0);
    let mut kept = keep();
    kept.ui = blue.map.clone();
    let mut next = burning([4.0; 2], &[10.0], 0.0);
    next.ui = frame().map;
    next.ui.params.grid_size = [0, 0];
    assert_eq!(picture(&gpu, &[kept.clone(), next.clone()]), WHOLE);
    next.ui = blue.map;
    assert_eq!(picture(&gpu, &[kept, next]), [BLUE; 16]);
}

/// There is a texture for the picture only from the frame that asks for it to the last that shows
/// it.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn the_picture_is_held_only_while_it_is_shown() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let mut renderer = Renderer::new(&gpu, OFFSCREEN_FORMAT);
    let mut held = |mut frame: Frame| {
        renderer.take(&mut frame);
        drawn(&gpu, &mut renderer, SIZE);
        renderer.kept.is_some()
    };
    assert!(!held(frame()));
    assert!(held(keep()));
    assert!(held(burning([4.0; 2], &[10.0], 0.0)));
    assert!(!held(frame()));
}

/// With no picture kept (the graphics were lost since) the paper is bare.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_picture_never_kept_is_bare_paper() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let turned = with(burning([4.0; 2], &[10.0], 5.0), |p| p.paper = [0.0, 1.0]);
    assert!(all(&picture(&gpu, &[turned]), [1.0; 3]));
}

/// A window resized since stretches the picture and the field with it.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_resize_stretches_the_picture() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let mut renderer = Renderer::new(&gpu, OFFSCREEN_FORMAT);
    renderer.take(&mut keep());
    drawn(&gpu, &mut renderer, SIZE);
    // Twice as large; the right half has burnt away.
    renderer.take(&mut burning([4.0, 8.0], &[10.0, 0.0], 0.5));
    let large = drawn(&gpu, &mut renderer, [8, 8]);
    assert_eq!(large[0], WHOLE[0]);
    assert_eq!(large[7 * 8], BLACK);
    assert_eq!(large[7], BLACK, "past the console, as the scene there is");
}

/// Its colour drained, each pixel is as bright as it was, and grey.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn the_drained_picture_is_grey() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let drained = with(burning([4.0; 2], &[10.0], 0.0), |p| p.drain = 1.0);
    let picture = picture(&gpu, &[keep(), drained]);
    assert!(all(&picture[..2], [0.2126; 3]), "{picture:?}");
    assert!(all(&picture[2..4], [0.7152; 3]), "{picture:?}");
}

/// On paper a glyph is whole in ink, the map's (dark red) as a free one (white), and the ground is
/// bare: lit (the green cell) or under a tint, with bloom or without.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn the_turned_picture_is_ink_on_paper() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let mut turned = with(burning([4.0; 2], &[10.0], 5.0), |p| {
        p.paper = [0.0, 1.0];
        p.ink = [0.0, 0.0, 0.5];
    });
    turned.glyphs.instances = Some(Vec::new());
    for bloom in [false, true] {
        let mut kept = keep();
        kept.glyphs.instances = Some(glyph([2.0; 2], [1.0; 4]));
        kept.post.bloom = bloom;
        kept.post.tints = vec![ascmearc_engine::Tint {
            clip: Rect {
                min: [0.0; 2],
                max: [4.0; 2],
            },
            color: [1.0, 1.0, 1.0, 0.5],
            falloff: None,
        }];
        let picture = picture(&gpu, &[kept, turned.clone()]);
        for (i, pixel) in picture.iter().enumerate() {
            let inked = i % 4 / 2 == i / 8;
            let to = if inked { [0.0, 0.0, 0.5] } else { [1.0; 3] };
            assert!(all(&[*pixel], to), "{bloom} {i} {picture:?}");
        }
    }
}

/// Two seconds of charring (from white to half grey, the heat green), a second of flames, a
/// second of char, and then the scene under it.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn each_stage_in_turn_charring_flames_char_and_the_scene() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    // Of bare paper, all over.
    let at = |time: f32| {
        let staged = with(burning([4.0; 2], &[10.0], time), |p| {
            p.paper = [0.0, 1.0];
            (p.scorch, p.flame, p.cooling) = (2.0, 1.0, 1.0);
            p.tints = [1.0, 0.8, 0.6, 0.5].map(|v| [v; 3]);
            p.heat = [0.0, 0.5, 0.0];
            (p.charcoal, p.glow, p.embers) = ([0.2, 0.0, 0.0], [0.0, 0.2, 0.0], 0.5);
        });
        picture(&gpu, &[staged])
    };
    assert!(all(&at(7.9), [1.0; 3]));
    assert!(all(&at(9.0), [0.7; 3]));
    // Near the front the heat, in the last quarter: (0.8)² of it.
    assert!(all(&at(9.9), [0.515, 0.835, 0.515]));
    assert!(all(&at(10.5), [0.2, 0.15, 0.0]));
    assert!(all(&at(11.5), [0.2, 0.05, 0.0]));
    assert_eq!(at(12.0), [BLUE; 16]);
}

/// Two texels a cell wide side by side, catching at 0 and 4: between their centres the moment
/// runs from 0 to 4, so the front burns half of a cell, pixel by pixel.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn the_front_moves_between_the_texels_finer_than_a_cell() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let burnt = |time: f32| {
        let next = burning([2.0, 4.0], &[0.0, 4.0], time);
        let picture = picture(&gpu, &[keep(), next]);
        [0, 1, 2, 3].map(|x| picture[x] == BLUE)
    };
    assert_eq!(burnt(0.5), [true, false, false, false]);
    assert_eq!(burnt(3.5), [true, true, true, false]);
    assert_eq!(burnt(4.0), [true; 4]);
}

/// The ash crumbles each pixel at its own moment within `ash` seconds, the front's noise puts
/// each off by up to `fray` either way: none has gone before the first, all have after the last,
/// and in between some have and some have not.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn the_edge_is_ragged_within_the_time_it_is_given() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    for (ash, fray, from, to) in [(2.0, 0.0, 1.0, 3.0), (0.0, 1.0, 0.0, 2.0)] {
        let gone = |time: f32| {
            let next = with(burning([4.0; 2], &[1.0], time), |p| {
                (p.ash, p.fray) = (ash, fray);
                p.charcoal = [1.0, 0.0, 0.0];
            });
            let picture = picture(&gpu, &[keep(), next]);
            picture.iter().filter(|&&p| p == BLUE).count()
        };
        assert_eq!((gone(from - 0.01), gone(to)), (0, 16), "{ash} {fray}");
        let halfway: Vec<usize> = (1..10)
            .map(|k| gone(from + (to - from) * k as f32 / 10.0))
            .collect();
        assert!(halfway.is_sorted(), "{halfway:?}");
        assert!(halfway.iter().any(|n| (1..16).contains(n)), "{halfway:?}");
    }
}

/// The free glyphs' first part is under the picture, the rest over it.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn the_picture_lies_between_the_glyphs_two_parts() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let mut next = burning([4.0; 2], &[10.0], 0.0);
    let white = [1.0; 4];
    let glyphs = [glyph([0.0, 0.0], white), glyph([2.0, 2.0], white)].concat();
    next.glyphs.instances = Some(glyphs);
    next.glyphs.split = 1;
    let picture = picture(&gpu, &[keep(), next]);
    assert_eq!(picture[0], WHOLE[0], "under it");
    assert_eq!(picture[15], [255; 4], "over it");
}
