//! The warp (`Post::warp`, the screen pass's displacement) on a real device: a map of
//! two-pixel cells, each its own colour, read where the warp moves it, pixel by pixel against
//! the CPU reference (`Warp::source`, bilinear between the picture's pixels), with bloom and
//! without.

use super::tests::{console, fresh, linear, painted, srgb};
use super::*;
use crate::frontend::{Rect, Ring, Sway, Warp};

const SIZE: [u32; 2] = [16, 12];

/// Each cell's colour from its top-left pixel: no two cells alike.
fn cells() -> Frame {
    painted(SIZE, |x, y| {
        [(x * 15) as u8, (y * 20) as u8, (255 - x * 10) as u8, 255]
    })
}

/// A warp over the clip from (2, 2) to (14, 10).
fn warp(sway: Sway, rings: Vec<Ring>) -> Warp {
    Warp {
        clip: Rect {
            min: [2.0; 2],
            max: [14.0, 10.0],
        },
        sway,
        rings,
    }
}

/// The picture `plain` read at `at` between its pixels, as the screen pass reads the scene
/// (in linear colour), back to sRGB bytes.
fn bilinear(plain: &[[u8; 4]], at: [f32; 2]) -> [u8; 4] {
    let (w, h) = (SIZE[0] as i32, SIZE[1] as i32);
    let q = [at[0] - 0.5, at[1] - 0.5];
    let i = q.map(|v| v.floor());
    let f = [q[0] - i[0], q[1] - i[1]];
    let texel = |x: i32, y: i32| plain[(y.clamp(0, h - 1) * w + x.clamp(0, w - 1)) as usize];
    let (x, y) = (i[0] as i32, i[1] as i32);
    let corners = [
        texel(x, y),
        texel(x + 1, y),
        texel(x, y + 1),
        texel(x + 1, y + 1),
    ];
    let mut out = [255; 4];
    for (c, out) in out.iter_mut().enumerate().take(3) {
        let [a, b, d, e] = corners.map(|p| linear(p[c]));
        let top = a + (b - a) * f[0];
        let bottom = d + (e - d) * f[0];
        *out = srgb(top + (bottom - top) * f[1]);
    }
    out
}

/// Draws `frame` with `w` as its warp and checks every pixel against the reference: outside
/// the clip and where nothing moves, the picture without it to the byte; elsewhere the
/// picture read at `Warp::source` within one step. Gives how many pixels moved.
fn matches_reference(gpu: &Gpu, frame: &Frame, w: &Warp) -> usize {
    let plain = fresh(gpu, frame, SIZE);
    let mut warped = frame.clone();
    warped.post.warp = Some(w.clone());
    let shown = fresh(gpu, &warped, SIZE);
    let mut moved = 0;
    for (i, (&pixel, &before)) in shown.iter().zip(&plain).enumerate() {
        let at = [
            (i as u32 % SIZE[0]) as f32 + 0.5,
            (i as u32 / SIZE[0]) as f32 + 0.5,
        ];
        let bloom = frame.post.bloom;
        if w.displacement(at) == [0.0; 2] {
            assert_eq!(pixel, before, "{at:?}, bloom {bloom}: unmoved");
            continue;
        }
        let want = bilinear(&plain, w.source(at));
        let near = (pixel.iter().zip(want)).all(|(&a, b)| a.abs_diff(b) <= 1);
        assert!(near, "{at:?}, bloom {bloom}: {pixel:?}, not {want:?}");
        moved += usize::from(pixel != before);
    }
    moved
}

/// A warp that moves nothing (no sway, no rings) draws the picture without one, to the byte,
/// with bloom and without; and so does a frame with none after one with a warp.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_warp_that_moves_nothing_is_the_picture_without_one() {
    let Some(gpu) = test_gpu::shared() else {
        return;
    };
    let mut frame = cells();
    for bloom in [false, true] {
        frame.post.bloom = bloom;
        let plain = fresh(&gpu, &frame, SIZE);
        let mut still = frame.clone();
        still.post.warp = Some(warp(Sway::default(), Vec::new()));
        assert_eq!(fresh(&gpu, &still, SIZE), plain, "bloom {bloom}");

        let mut renderer = Renderer::new(&gpu, OFFSCREEN_FORMAT);
        let mut moving = frame.clone();
        let sway = Sway {
            amplitude: [1.0, 1.0],
            phase: 0.7,
            wavelength: 0.0,
        };
        moving.post.warp = Some(warp(sway, Vec::new()));
        renderer.take(&mut moving);
        assert_ne!(tests_drawn(&gpu, &mut renderer), plain, "bloom {bloom}");
        renderer.take(&mut frame.clone());
        assert_eq!(tests_drawn(&gpu, &mut renderer), plain, "bloom {bloom}");
    }
}

fn tests_drawn(gpu: &Gpu, renderer: &mut Renderer) -> Vec<[u8; 4]> {
    let target = Offscreen::new(gpu, SIZE);
    renderer.draw(target.view(), SIZE);
    target.read(gpu).unwrap().as_chunks::<4>().0.to_vec()
}

/// A sway of a whole pixel across moves the picture inside the clip one column to the right
/// (its left column held at the clip's edge), and leaves the outside as it was.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_whole_pixel_sway_moves_the_picture_one_column() {
    let Some(gpu) = test_gpu::shared() else {
        return;
    };
    let mut frame = cells();
    let sway = Sway {
        amplitude: [1.0, 0.0],
        phase: std::f32::consts::FRAC_PI_2,
        wavelength: 0.0,
    };
    for bloom in [false, true] {
        frame.post.bloom = bloom;
        let w = warp(sway, Vec::new());
        let moved = matches_reference(&gpu, &frame, &w);
        // Every cell boundary inside the clip, over its eight rows.
        assert!(moved >= 5 * 8, "bloom {bloom}: {moved}");
    }
}

/// A slow waver (a sway with a wavelength) and a ring each read the picture between its
/// pixels where the reference says, with bloom and without.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_wave_and_a_ring_read_the_picture_where_the_reference_does() {
    let Some(gpu) = test_gpu::shared() else {
        return;
    };
    let mut frame = cells();
    let wave = Sway {
        amplitude: [0.8, 0.6],
        phase: 0.3,
        wavelength: 6.0,
    };
    let ring = Ring {
        center: [8.0, 6.0],
        radius: 3.0,
        width: 2.0,
        strength: 1.5,
    };
    for bloom in [false, true] {
        frame.post.bloom = bloom;
        for w in [
            warp(wave, Vec::new()),
            warp(Sway::default(), vec![ring]),
            warp(
                wave,
                vec![
                    ring,
                    Ring {
                        center: [3.0, 3.0],
                        ..ring
                    },
                ],
            ),
        ] {
            let moved = matches_reference(&gpu, &frame, &w);
            assert!(moved > 0, "bloom {bloom}: {w:?}");
        }
    }
}

/// The UI console is drawn over the warped picture untouched: its red ink and green
/// background where they were, with bloom and without.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn the_ui_is_drawn_over_the_warp_untouched() {
    let Some(gpu) = test_gpu::shared() else {
        return;
    };
    let mut frame = cells();
    frame.ui = console();
    let sway = Sway {
        amplitude: [1.5, 1.0],
        phase: 0.4,
        wavelength: 0.0,
    };
    for bloom in [false, true] {
        frame.post.bloom = bloom;
        let plain = fresh(&gpu, &frame, SIZE);
        let mut warped = frame.clone();
        // Over the whole screen, the UI's corner too.
        warped.post.warp = Some(Warp {
            clip: Rect {
                min: [0.0; 2],
                max: SIZE.map(|side| side as f32),
            },
            ..warp(sway, Vec::new())
        });
        let shown = fresh(&gpu, &warped, SIZE);
        // The UI's top two cells: red ink, a green background.
        for (x, y) in [(0, 0), (1, 1), (2, 0), (3, 1)] {
            let i = y * SIZE[0] as usize + x;
            assert_eq!(shown[i], plain[i], "({x}, {y}), bloom {bloom}");
        }
        assert_ne!(shown, plain, "bloom {bloom}");
    }
}

/// One renderer drawing a warp at another size, with bloom and without, draws what a new one
/// does (the warp's scene made anew).
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_warp_survives_a_resize() {
    let Some(gpu) = test_gpu::shared() else {
        return;
    };
    let mut frame = cells();
    let sway = Sway {
        amplitude: [0.5, 0.5],
        phase: 1.0,
        wavelength: 5.0,
    };
    frame.post.warp = Some(warp(sway, Vec::new()));
    for bloom in [false, true] {
        frame.post.bloom = bloom;
        let mut renderer = Renderer::new(&gpu, OFFSCREEN_FORMAT);
        renderer.take(&mut frame.clone());
        for size in [SIZE, [10, 8]] {
            let target = Offscreen::new(&gpu, size);
            renderer.draw(target.view(), size);
            let shown = target.read(&gpu).unwrap().as_chunks::<4>().0.to_vec();
            assert_eq!(shown, fresh(&gpu, &frame, size), "{size:?}, bloom {bloom}");
        }
    }
}
