//! The renderer on a real device, drawing small frames made by hand into an [`Offscreen`] (no
//! window), on the one device the crate's tests share (`test_gpu.rs`, which also says what
//! happens where there is no adapter; the shaders are still compiled there, `shaders.rs`). Every
//! test here draws, so each is `#[ignore]`d: run them with `--ignored` (`test_gpu.rs`).

use super::test_gpu::SharedGpu;
use super::*;
use ascmearc_engine::{
    Atlas, Bitmap, Cells, Console, ConsoleParams, Falloff, Frost, GLYPH_CRISP, GLYPH_MORPH,
    GlyphInstance, Haze, Multisampling, PointLight, Rect, SDF_EDGE, SDF_RANGE, Solid, Tint,
};
use ascmearc_engine::{CreatureShadows, Light, LightCells, LightMode, LightParams};

const SIZE: [u32; 2] = [4, 4];
pub(super) const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
pub(super) const BLACK: [u8; 4] = [0, 0, 0, 255];
pub(super) const WHITE: [u8; 4] = [255, 255, 255, 255];

/// The device the crate's GPU tests share, this test's alone until it is dropped.
fn gpu() -> Option<SharedGpu> {
    super::test_gpu::shared()
}

/// A console of two by two cells of two pixels each, over the whole target, its glyphs from
/// an atlas of two slots: slot 0 empty, slot 1 all ink. The top-left cell is red ink, the
/// top-right a green background, the bottom two nothing drawn on black.
pub(super) fn console() -> Console {
    let mut cells = Cells {
        size: [2, 2],
        glyphs: vec![0; 16],
        fg: [RED, BLACK, BLACK, BLACK].concat(),
        bg: [BLACK, GREEN, BLACK, BLACK].concat(),
        anims: vec![0; 16],
        ground: Vec::new(),
        shiny: Vec::new(),
    };
    cells.glyphs[0] = 1;
    Console {
        params: ConsoleParams {
            cell_size: [2.0; 2],
            clip_max: [4.0; 2],
            grid_size: [2, 2],
            atlas_columns: 2,
            supersample: 1,
            ..ConsoleParams::default()
        },
        cells: Some(cells),
    }
}

/// A first frame: everything a host needs, the console above as the map (a copy of it is the
/// frame of the host's capture tests, `crates/ascmearc-host/src/headless.rs`).
pub(crate) fn frame() -> Frame {
    let bitmap = Bitmap {
        size: [4, 2],
        pixels: [0, 0, 255, 255].repeat(2),
    };
    Frame {
        atlas: Some(Atlas {
            crisp: bitmap.clone(),
            smooth: bitmap.clone(),
            sdf: bitmap,
            chars: Vec::new(),
        }),
        map: console(),
        ..Frame::default()
    }
}

/// A free glyph of solid ink over the cell whose top-left corner is `at`.
pub(super) fn glyph(at: [f32; 2], color: [f32; 4]) -> Vec<GlyphInstance> {
    vec![GlyphInstance {
        min: at,
        max: [at[0] + 2.0, at[1] + 2.0],
        turn: [1.0, 0.0],
        color,
        glyph: [1, GLYPH_CRISP, 0, 0],
        ..GlyphInstance::default()
    }]
}

/// Takes the frames in order and draws the last: the picture's pixels, row by row.
pub(super) fn picture(gpu: &Gpu, frames: &[Frame]) -> Vec<[u8; 4]> {
    let mut renderer = Renderer::new(gpu, OFFSCREEN_FORMAT);
    for frame in frames {
        renderer.take(&mut frame.clone());
    }
    shown(gpu, &mut renderer)
}

fn shown(gpu: &Gpu, renderer: &mut Renderer) -> Vec<[u8; 4]> {
    drawn(gpu, renderer, SIZE)
}

/// What `renderer` draws into a target of `size` pixels.
pub(super) fn drawn(gpu: &Gpu, renderer: &mut Renderer, size: [u32; 2]) -> Vec<[u8; 4]> {
    let target = Offscreen::new(gpu, size);
    renderer.draw(target.view(), size);
    let pixels = target.read(gpu).unwrap();
    pixels.as_chunks::<4>().0.to_vec()
}

/// The pixel at (x, y), y down.
pub(super) fn at(picture: &[[u8; 4]], x: usize, y: usize) -> [u8; 4] {
    picture[y * SIZE[0] as usize + x]
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_console_is_drawn_cell_by_cell_from_the_top_left() {
    let Some(gpu) = gpu() else { return };
    let picture = picture(&gpu, &[frame()]);
    for (x, y) in [(0, 0), (1, 1)] {
        assert_eq!(at(&picture, x, y), RED, "({x}, {y})");
    }
    for (x, y) in [(2, 0), (3, 1)] {
        assert_eq!(at(&picture, x, y), GREEN, "({x}, {y})");
    }
    for (x, y) in [(0, 2), (3, 3)] {
        assert_eq!(at(&picture, x, y), BLACK, "({x}, {y})");
    }
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn the_layers_lie_in_order() {
    let Some(gpu) = gpu() else { return };
    let mut first = frame();
    first.glyphs.instances = Some(glyph([0.0, 2.0], [1.0; 4]));
    let free = picture(&gpu, std::slice::from_ref(&first));
    assert_eq!(at(&free, 0, 3), WHITE);
    assert_eq!(at(&free, 1, 2), WHITE);
    assert_eq!(at(&free, 2, 3), BLACK);
    assert_eq!(at(&free, 0, 0), RED);

    // The tint over both, on the left half only: half white over red is 188 in sRGB's green and blue.
    first.post.tints = vec![flat([2.0, 4.0], [1.0, 1.0, 1.0, 0.5])];
    let tinted = picture(&gpu, std::slice::from_ref(&first));
    // Within one step: devices round the blend apart (Metal 188, lavapipe 187).
    let blended = at(&tinted, 0, 0);
    let near = |a: [u8; 4], b: [u8; 4]| (0..4).all(|i| a[i].abs_diff(b[i]) <= 1);
    assert!(near(blended, [255, 188, 188, 255]), "{blended:?}");
    assert_eq!(at(&tinted, 0, 3), WHITE);
    assert_eq!(at(&tinted, 2, 0), GREEN);

    // The UI console over the tint: the same cells there are drawn as they are.
    first.ui = console();
    let ui = picture(&gpu, &[first]);
    assert_eq!(at(&ui, 0, 0), RED);
    assert_eq!(at(&ui, 2, 0), GREEN);
}

/// A tint the same everywhere over the rectangle from the top-left corner to `max`.
fn flat(max: [f32; 2], color: [f32; 4]) -> Tint {
    Tint {
        clip: Rect { min: [0.0; 2], max },
        color,
        falloff: None,
    }
}

/// Several tints are drawn in the frame's order, each with its own colour, and a frame with
/// fewer draws only its own.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn tints_are_drawn_in_order() {
    let Some(gpu) = gpu() else { return };
    let mut first = frame();
    let red = flat([4.0; 2], [1.0, 0.0, 0.0, 1.0]);
    let green = flat([2.0, 4.0], [0.0, 1.0, 0.0, 0.5]);
    first.post.tints = vec![red, green];
    let both = picture(&gpu, std::slice::from_ref(&first));
    // Half green over red, on the left half; red alone on the right.
    let blended = at(&both, 0, 3);
    let near = |a: [u8; 4], b: [u8; 4]| (0..4).all(|i| a[i].abs_diff(b[i]) <= 1);
    assert!(near(blended, [188, 188, 0, 255]), "{blended:?}");
    assert_eq!(at(&both, 3, 3), RED);
    // The other way round, the red covers the green.
    first.post.tints = vec![green, red];
    assert_eq!(picture(&gpu, std::slice::from_ref(&first)), vec![RED; 16]);
    // One renderer, the order turned the next frame: the kept uniforms take the new tints.
    let mut renderer = Renderer::new(&gpu, OFFSCREEN_FORMAT);
    first.post.tints = vec![red, green];
    renderer.take(&mut first.clone());
    first.post.tints = vec![green, red];
    renderer.take(&mut first.clone());
    assert_eq!(shown(&gpu, &mut renderer), vec![RED; 16]);
    // A frame with none after them shows none.
    let mut renderer = Renderer::new(&gpu, OFFSCREEN_FORMAT);
    renderer.take(&mut first.clone());
    first.post.tints.clear();
    renderer.take(&mut first);
    assert_eq!(shown(&gpu, &mut renderer), picture(&gpu, &[frame()]));
}

/// A shaped tint (black, darkest away from a centre off the middle, clipped to less than the
/// screen) over white, pixel by pixel as its reference `Tint::opacity` has it, with bloom and
/// without.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_shaped_tint_is_its_reference_on_every_pixel() {
    let Some(gpu) = gpu() else { return };
    const SIDE: u32 = 16;
    let cells = [SIDE / 2; 2];
    let count = (cells[0] * cells[1]) as usize;
    let mut white = frame();
    white.map = Console {
        params: ConsoleParams {
            clip_max: [SIDE as f32; 2],
            grid_size: cells,
            ..console().params
        },
        cells: Some(Cells {
            size: cells,
            glyphs: vec![0; count * 4],
            fg: BLACK.repeat(count),
            bg: WHITE.repeat(count),
            anims: vec![0; count * 4],
            ground: Vec::new(),
            shiny: Vec::new(),
        }),
    };
    let tint = Tint {
        clip: Rect {
            min: [1.0, 2.0],
            max: [15.0, 16.0],
        },
        color: [0.0, 0.0, 0.0, 0.9],
        falloff: Some(Falloff {
            center: [6.0, 9.0],
            radius: [9.0, 6.0],
            inner: 0.3,
            ends: [0.1, 1.0],
        }),
    };
    white.post.tints = vec![tint];
    for bloom in [false, true] {
        white.post.bloom = bloom;
        let shown = fresh(&gpu, &white, [SIDE; 2]);
        for (i, pixel) in shown.iter().enumerate() {
            let (x, y) = ((i as u32 % SIDE) as f32, (i as u32 / SIDE) as f32);
            let inside = (1.0..15.0).contains(&x) && (2.0..16.0).contains(&y);
            let opacity = if inside {
                tint.opacity([x + 0.5, y + 0.5])
            } else {
                0.0
            };
            let linear = 1.0 - opacity;
            let srgb = if linear <= 0.003_130_8 {
                linear * 12.92
            } else {
                1.055 * linear.powf(1.0 / 2.4) - 0.055
            };
            let want = (srgb * 255.0).round() as u8;
            let expected = [want, want, want, 255];
            assert!(
                (0..4).all(|c| pixel[c].abs_diff(expected[c]) <= 1),
                "({x}, {y}), bloom {bloom}: {pixel:?}, not {expected:?}"
            );
        }
        // The shape shows: lighter near the centre than at the far corner.
        assert!(shown[(9 * SIDE + 6) as usize][0] > shown[(15 * SIDE + 14) as usize][0] + 50);
    }
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn what_a_frame_does_not_carry_stays_as_it_was() {
    let Some(gpu) = gpu() else { return };
    let mut first = frame();
    first.glyphs.instances = Some(glyph([2.0, 2.0], [1.0; 4]));
    let whole = picture(&gpu, std::slice::from_ref(&first));
    // The next frame carries the parameters alone.
    let mut next = first.clone();
    next.atlas = None;
    next.map.cells = None;
    next.glyphs.instances = None;
    assert_eq!(picture(&gpu, &[first.clone(), next.clone()]), whole);
    // And a frame with an empty list of quads draws none.
    next.glyphs.instances = Some(Vec::new());
    assert_eq!(
        picture(&gpu, &[first.clone(), next]),
        picture(&gpu, &[frame()])
    );
}

/// A long list of free glyphs, then a short one and frames that carry none: the glyphs' buffer
/// shrinks to fit within some frames, and the frames after it still draw the short list's glyph.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn the_glyph_buffer_shrinks_and_keeps_drawing_what_it_was_given() {
    let Some(gpu) = gpu() else { return };
    let mut renderer = Renderer::new(&gpu, OFFSCREEN_FORMAT);
    let mut long = frame();
    long.glyphs.instances = Some(glyph([0.0, 2.0], [1.0; 4]).repeat(16));
    renderer.take(&mut long);
    let mut short = frame();
    short.glyphs.instances = Some(glyph([0.0, 2.0], [1.0; 4]));
    let whole = picture(&gpu, std::slice::from_ref(&short));
    renderer.take(&mut short.clone());
    let size = |renderer: &Renderer| {
        let slice = renderer.glyph_instances.slice().expect("glyphs");
        slice.buffer().size()
    };
    let long_size = size(&renderer);
    let mut next = short;
    next.atlas = None;
    next.map.cells = None;
    next.glyphs.instances = None;
    // Well past the frames it waits.
    for _ in 0..10_000 {
        if size(&renderer) < long_size {
            break;
        }
        renderer.take(&mut next.clone());
    }
    assert!(size(&renderer) * 4 <= long_size, "{}", size(&renderer));
    assert_eq!(shown(&gpu, &mut renderer), whole);
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn bloom_adds_a_halo_to_what_is_overbright_and_changes_nothing_else() {
    let Some(gpu) = gpu() else { return };
    let mut first = frame();
    first.glyphs.instances = Some(glyph([0.0, 2.0], [1.0; 4]));
    let plain = picture(&gpu, std::slice::from_ref(&first));
    // Nothing is brighter than white: with bloom the picture is the same.
    first.post.bloom = true;
    assert_eq!(picture(&gpu, std::slice::from_ref(&first)), plain);
    // A glyph four times white lights the black beside it.
    first.glyphs.instances = Some(glyph([0.0, 2.0], [4.0, 4.0, 4.0, 1.0]));
    let glowing = picture(&gpu, &[first]);
    assert_eq!(at(&glowing, 0, 3), WHITE);
    assert!(at(&glowing, 2, 3)[0] > 0, "{:?}", at(&glowing, 2, 3));
}

/// Eye adaptation: a frame much of whose screen is overbright dims the rest (the red cell), at once
/// with no time since the last frame drawn; dark frames after it bring the exposure back, slowly,
/// to exactly 1. The UI is drawn over all of it, never dimmed.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_bright_flash_dims_the_rest_and_dark_frames_bring_it_back() {
    let Some(gpu) = gpu() else { return };
    let mut dark = frame();
    dark.post.bloom = true;
    let plain = picture(&gpu, std::slice::from_ref(&dark));
    assert_eq!(at(&plain, 0, 0), RED);
    let mut bright = dark.clone();
    bright.glyphs.instances = Some(glyph([0.0, 2.0], [4.0, 4.0, 4.0, 1.0]));

    let mut renderer = Renderer::new(&gpu, OFFSCREEN_FORMAT);
    renderer.take(&mut bright.clone());
    let red = |picture: &[[u8; 4]]| at(picture, 0, 0)[0];
    let first = shown(&gpu, &mut renderer);
    let flash = red(&first);
    // A quarter of the screen four times white: the deepest dip, to `EXPOSURE_MIN`, though the
    // halos add a little back.
    assert!(flash < 200, "{flash}");
    // The flash itself is not dimmed.
    assert_eq!(at(&first, 0, 3), WHITE);

    // Dark frames, a sixtieth of a second apart: the halos are gone at once, but the dip comes
    // back slowly, frame by frame.
    let mut step = |time: f32| {
        let mut next = dark.clone();
        next.time = time;
        next.glyphs.instances = Some(Vec::new());
        renderer.take(&mut next);
        shown(&gpu, &mut renderer)
    };
    let mut last = red(&step(1.0 / 60.0));
    assert!(last < 200, "{last}");
    for n in 2..90 {
        let next = red(&step(n as f32 / 60.0));
        assert!(next >= last, "frame {n}: {last} then {next}");
        if n == 30 {
            // Half a second on, still dimmed.
            assert!(next < 252, "{next}");
        }
        last = next;
    }
    assert_eq!(last, 255);
    assert_eq!(step(2.0), plain);
}

/// Bloom turned off in a dip and on again a frame later: the exposure is not the dip's, it is
/// at its target at once (a dark frame: exactly the picture without the flash).
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn bloom_turned_on_again_starts_from_no_dip() {
    let Some(gpu) = gpu() else { return };
    let mut dark = frame();
    dark.post.bloom = true;
    dark.glyphs.instances = Some(Vec::new());
    let plain = picture(&gpu, std::slice::from_ref(&dark));
    let mut bright = dark.clone();
    bright.glyphs.instances = Some(glyph([0.0, 2.0], [4.0, 4.0, 4.0, 1.0]));

    let mut renderer = Renderer::new(&gpu, OFFSCREEN_FORMAT);
    renderer.take(&mut bright.clone());
    assert!(at(&shown(&gpu, &mut renderer), 0, 0)[0] < 245);
    for (n, bloom) in [(1, false), (2, true)] {
        let mut next = dark.clone();
        next.time = n as f32 / 60.0;
        next.post.bloom = bloom;
        renderer.take(&mut next);
        let picture = shown(&gpu, &mut renderer);
        if bloom {
            assert_eq!(picture, plain);
        }
    }
}

/// With the UI out of the scene, nothing of bloom reaches it: a flash under it neither dims nor
/// lights its ink, and with nothing overbright the picture is the one without bloom.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn the_ui_is_drawn_over_bloom_untouched() {
    let Some(gpu) = gpu() else { return };
    let mut first = frame();
    // The map has no ink; the UI has the red ink and no background.
    first.map.cells.as_mut().unwrap().glyphs = vec![0; 16];
    first.ui = console();
    first.ui.cells.as_mut().unwrap().bg = vec![0; 16];
    let plain = picture(&gpu, std::slice::from_ref(&first));
    assert_eq!(at(&plain, 0, 0), RED);
    first.post.bloom = true;
    assert_eq!(picture(&gpu, std::slice::from_ref(&first)), plain);
    first.glyphs.instances = Some(glyph([0.0, 2.0], [4.0, 4.0, 4.0, 1.0]));
    let flash = picture(&gpu, &[first]);
    assert_eq!(at(&flash, 0, 0), RED);
    // The map's green background beside it is dimmed (and lit by the halos less than that).
    assert!(at(&flash, 2, 0)[1] < 255, "{:?}", at(&flash, 2, 0));
}

/// A map of `size` pixels in cells of two, each cell's background `bg` of its top-left pixel,
/// with no ink.
pub(super) fn painted(size: [u32; 2], bg: impl Fn(u32, u32) -> [u8; 4]) -> Frame {
    let cells = size.map(|side| side.div_ceil(2));
    let count = (cells[0] * cells[1]) as usize;
    let clip = size.map(|side| side as f32);
    let mut frame = frame();
    frame.map = Console {
        params: ConsoleParams {
            clip_max: clip,
            grid_size: cells,
            ..console().params
        },
        cells: Some(Cells {
            size: cells,
            glyphs: vec![0; count * 4],
            fg: BLACK.repeat(count),
            bg: (0..cells[1])
                .flat_map(|y| (0..cells[0]).map(move |x| (x, y)))
                .flat_map(|(x, y)| bg(x * 2, y * 2))
                .collect(),
            anims: vec![0; count * 4],
            ground: Vec::new(),
            shiny: Vec::new(),
        }),
    };
    frame
}

/// A frost over the rectangle from `min` to `max`.
fn frost(min: [f32; 2], max: [f32; 2], sigma: f32, tint: [f32; 4]) -> Frost {
    Frost {
        clip: Rect { min, max },
        sigma,
        tint,
        haze: Haze::default(),
    }
}

/// An sRGB byte as linear colour, and back.
pub(super) fn linear(byte: u8) -> f32 {
    let srgb = f32::from(byte) / 255.0;
    if srgb <= 0.040_45 {
        srgb / 12.92
    } else {
        ((srgb + 0.055) / 1.055).powf(2.4)
    }
}

pub(super) fn srgb(linear: f32) -> u8 {
    let srgb = if linear <= 0.003_130_8 {
        linear * 12.92
    } else {
        1.055 * linear.powf(1.0 / 2.4) - 0.055
    };
    (srgb * 255.0).round() as u8
}

/// A clip covers the pixels whose centres lie in it, of the target alone: a part of a pixel by
/// its half, nothing where the clip is off the target, empty, or turned inside out.
#[test]
fn a_clip_covers_the_pixels_whose_centres_lie_in_it() {
    let covered = |min, max| super::covered(Rect { min, max }, [10, 8]);
    assert_eq!(covered([2.0, 1.0], [6.0, 4.0]), [2, 1, 4, 3]);
    assert_eq!(covered([2.5, 1.6], [6.5, 4.6]), [2, 2, 4, 3]);
    assert_eq!(covered([-3.0, -1.0], [99.0, 99.0]), [0, 0, 10, 8]);
    for (min, max) in [
        ([20.0, 0.0], [30.0, 8.0]),
        ([-9.0, 0.0], [-2.0, 8.0]),
        ([3.0, 3.0], [3.0, 3.0]),
        ([6.0, 4.0], [2.0, 1.0]),
    ] {
        let [_, _, w, h] = covered(min, max);
        assert_eq!(w * h, 0, "{min:?} {max:?}");
    }
}

/// Whether the `i`th pixel of a picture `width` wide, row by row, lies in `clip`.
fn within(clip: Rect, width: u32, i: usize) -> bool {
    let (x, y) = (
        (i as u32 % width) as f32 + 0.5,
        (i as u32 / width) as f32 + 0.5,
    );
    (clip.min[0]..clip.max[0]).contains(&x) && (clip.min[1]..clip.max[1]).contains(&y)
}

/// A frost over a flat colour is that colour with the tint over it (the blur of a flat colour
/// is the colour), and outside its clip the picture is the one without it, with bloom and
/// without. One renderer given another frost the next frame draws that one, and given none
/// after it draws the picture without.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_frost_over_a_flat_colour_is_that_colour_tinted() {
    let Some(gpu) = gpu() else { return };
    const SIZE: [u32; 2] = [16, 12];
    let color = [200, 90, 40, 255];
    let mut flat = painted(SIZE, |_, _| color);
    let tints = [[0.1, 0.3, 0.9, 0.35], [0.0; 4]];
    let frosts = tints.map(|tint| frost([3.0, 2.0], [11.0, 9.0], 1.5, tint));
    for bloom in [false, true] {
        flat.post.bloom = bloom;
        let plain = fresh(&gpu, &flat, SIZE);
        assert!(plain.iter().all(|&pixel| pixel == color), "bloom {bloom}");
        let mut renderer = Renderer::new(&gpu, OFFSCREEN_FORMAT);
        for frost in frosts {
            let mut frosted = flat.clone();
            frosted.post.frosts = vec![frost];
            renderer.take(&mut frosted);
            let shown = drawn(&gpu, &mut renderer, SIZE);
            let [r, g, b, a] = frost.tint;
            let mix = |byte, tint| srgb(linear(byte) + (tint - linear(byte)) * a);
            let tinted = [mix(color[0], r), mix(color[1], g), mix(color[2], b), 255];
            for (i, (&pixel, &before)) in shown.iter().zip(&plain).enumerate() {
                if within(frost.clip, SIZE[0], i) {
                    let near = (0..4).all(|c| pixel[c].abs_diff(tinted[c]) <= 1);
                    assert!(near, "{i}, bloom {bloom}: {pixel:?}, not {tinted:?}");
                } else {
                    assert_eq!(pixel, before, "{i}, bloom {bloom}");
                }
            }
        }
        renderer.take(&mut flat.clone());
        assert_eq!(drawn(&gpu, &mut renderer, SIZE), plain, "bloom {bloom}");
    }
}

/// A frost's haze bends the edge between a black half and a white one, another way a moment
/// later, and parts its colours; the picture outside the clip stays.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_haze_bends_the_picture_under_its_frost() {
    let Some(gpu) = gpu() else { return };
    const SIZE: [u32; 2] = [64, 32];
    let halves = painted(SIZE, |x, _| if x < 32 { BLACK } else { WHITE });
    let mut glass = frost([8.0, 4.0], [56.0, 28.0], 1.0, [0.0; 4]);
    let shown = |glass: Frost, time: f32| {
        let mut frosted = halves.clone();
        frosted.post.frosts = vec![glass];
        frosted.time = time;
        fresh(&gpu, &frosted, SIZE)
    };
    let still = shown(glass, 0.5);
    assert_eq!(still, shown(glass, 1.5), "no haze: the same at any time");
    glass.haze = Haze {
        bend: 2.0,
        wave: 4.0,
        pace: 1.0,
        split: 0.0,
    };
    let gray = |picture: &[[u8; 4]]| picture.iter().all(|p| p[0] == p[1] && p[1] == p[2]);
    let (bent, later) = (shown(glass, 0.5), shown(glass, 1.5));
    assert!(bent != still && bent != later && gray(&bent));
    for (i, (pixel, before)) in bent.iter().zip(&still).enumerate() {
        assert!(within(glass.clip, SIZE[0], i) || pixel == before, "{i}");
    }
    glass.haze.split = 0.6;
    assert!(!gray(&shown(glass, 0.5)), "the colours part");
}

/// A clip that covers no pixel draws nothing, and nothing after it is cut: the map and a tint,
/// each with its clip empty or past the target's far corner, under a tint of the left half.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn an_empty_clip_draws_nothing() {
    let Some(gpu) = gpu() else { return };
    const SIZE: [u32; 2] = [8, 4];
    let tint = |min, max, color| Tint {
        clip: Rect { min, max },
        color,
        falloff: None,
    };
    let left = tint([0.0; 2], [4.0; 2], [0.0, 0.0, 1.0, 1.0]);
    let expected = |rest: [u8; 4]| -> Vec<[u8; 4]> {
        let pixel = |i| if i % 8 < 4 { [0, 0, 255, 255] } else { rest };
        (0..32).map(pixel).collect()
    };
    for (min, max) in [([0.0; 2], [0.0; 2]), ([20.0; 2], [30.0; 2])] {
        let mut white = painted(SIZE, |_, _| WHITE);
        white.post.tints = vec![tint(min, max, [1.0, 0.0, 0.0, 1.0]), left];
        assert_eq!(fresh(&gpu, &white, SIZE), expected(WHITE), "a tint {min:?}");
        let mut unseen = painted(SIZE, |_, _| WHITE);
        (unseen.map.params.clip_min, unseen.map.params.clip_max) = (min, max);
        unseen.post.tints = vec![left];
        assert_eq!(
            fresh(&gpu, &unseen, SIZE),
            expected(BLACK),
            "the map {min:?}"
        );
    }
}

/// A frost across the edge between a black half and a white one blurs the edge inside its
/// clip, and leaves it sharp outside, with bloom and without.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_frost_blurs_an_edge_inside_its_rect_only() {
    let Some(gpu) = gpu() else { return };
    const SIZE: [u32; 2] = [32, 16];
    let mut halves = painted(SIZE, |x, _| if x < 16 { BLACK } else { WHITE });
    let glass = frost([8.0, 4.0], [24.0, 12.0], 2.0, [0.0; 4]);
    for bloom in [false, true] {
        halves.post.bloom = bloom;
        let plain = fresh(&gpu, &halves, SIZE);
        let mut frosted = halves.clone();
        frosted.post.frosts = vec![glass];
        let shown = fresh(&gpu, &frosted, SIZE);
        let row = |picture: &[[u8; 4]], y: u32| -> Vec<u8> {
            let start = (y * SIZE[0]) as usize;
            picture[start..start + SIZE[0] as usize]
                .iter()
                .map(|pixel| pixel[0])
                .collect()
        };
        for y in 4..12 {
            let row = row(&shown, y);
            for x in [15, 16] {
                assert!(
                    row[x] > 0 && row[x] < 255,
                    "({x}, {y}), bloom {bloom}: {row:?}"
                );
            }
            // Darker towards the black side.
            assert!(
                row[13] < row[15] && row[15] < row[16] && row[16] < row[18],
                "{row:?}"
            );
        }
        for (i, (&pixel, &before)) in shown.iter().zip(&plain).enumerate() {
            if !within(glass.clip, SIZE[0], i) {
                assert_eq!(pixel, before, "{i}, bloom {bloom}");
            }
        }
        assert_eq!(row(&shown, 3)[15..17], [0, 255]);
    }
}

/// On a screen of an odd width the blur lies where the picture is: a row black on the left,
/// white on the right, and mid-grey at the middle pixel, blurred, stays the same seen from either
/// end (each pixel's light and its mirror's add up to white), with bloom and without.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_frost_on_an_odd_screen_is_not_shifted() {
    let Some(gpu) = gpu() else { return };
    const SIZE: [u32; 2] = [33, 4];
    let height = SIZE[1] as f32;
    let mut row = painted(SIZE, |_, _| WHITE);
    let black = |min: f32, max: f32, alpha: f32| Tint {
        clip: Rect {
            min: [min, 0.0],
            max: [max, height],
        },
        color: [0.0, 0.0, 0.0, alpha],
        falloff: None,
    };
    row.post.tints = vec![black(0.0, 16.0, 1.0), black(16.0, 17.0, 0.5)];
    row.post.frosts = vec![frost([0.0; 2], [33.0, height], 0.5, [0.0; 4])];
    for bloom in [false, true] {
        row.post.bloom = bloom;
        let shown = fresh(&gpu, &row, SIZE);
        let red = |x: usize| linear(shown[SIZE[0] as usize + x][0]);
        for x in 10..=16 {
            let sum = red(x) + red(32 - x);
            assert!((sum - 1.0).abs() < 0.02, "{x}, bloom {bloom}: {sum}");
        }
    }
}

/// The UI is drawn over a frost as it was: its opaque cells are the same to the byte, and
/// where its cells are clear the frost shows, with bloom and without.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn the_ui_over_a_frost_is_drawn_as_it_was() {
    let Some(gpu) = gpu() else { return };
    let mut first = painted(SIZE, |_, _| WHITE);
    // The UI's top cells are red ink and a green background, its bottom ones clear.
    first.ui = console();
    let ui = first.ui.cells.as_mut().unwrap();
    ui.bg[8..].fill(0);
    let tint = [0.0, 0.0, 1.0, 0.5];
    for bloom in [false, true] {
        first.post.bloom = bloom;
        let plain = fresh(&gpu, &first, SIZE);
        let mut frosted = first.clone();
        frosted.post.frosts = vec![frost([0.0; 2], [4.0; 2], 1.0, tint)];
        let shown = fresh(&gpu, &frosted, SIZE);
        assert_eq!(shown[..8], plain[..8], "bloom {bloom}");
        assert_eq!((at(&shown, 0, 0), at(&shown, 2, 0)), (RED, GREEN));
        // Half blue over white below them.
        let below = at(&shown, 1, 3);
        let expected = [srgb(0.5), srgb(0.5), 255, 255];
        assert!(
            (0..4).all(|c| below[c].abs_diff(expected[c]) <= 1),
            "bloom {bloom}: {below:?}"
        );
    }
}

/// A frost whose clip lies partly or wholly off the screen, or is empty or turned inside out,
/// draws what of it is on the screen and nothing else, and does not fail.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_frost_off_the_screen_draws_nothing_and_does_not_panic() {
    let Some(gpu) = gpu() else { return };
    let tint = [0.0, 0.0, 1.0, 1.0];
    for bloom in [false, true] {
        let mut first = frame();
        first.post.bloom = bloom;
        let plain = fresh(&gpu, &first, SIZE);
        for (min, max) in [
            ([10.0, 0.0], [20.0, 4.0]),
            ([-8.0, -8.0], [-1.0, -1.0]),
            ([1.0, 1.0], [1.0, 3.0]),
            ([3.0, 3.0], [1.0, 1.0]),
        ] {
            let mut frosted = first.clone();
            frosted.post.frosts = vec![frost(min, max, 1.0, tint)];
            assert_eq!(
                fresh(&gpu, &frosted, SIZE),
                plain,
                "{min:?} {max:?}, bloom {bloom}"
            );
        }
        // Partly off the screen: its part on it is drawn, the rest is not.
        let mut frosted = first.clone();
        frosted.post.frosts = vec![frost([-5.0, 2.0], [1.0, 9.0], 1.0, tint)];
        let shown = fresh(&gpu, &frosted, SIZE);
        let blue = [0, 0, 255, 255];
        for (i, (&pixel, &before)) in shown.iter().zip(&plain).enumerate() {
            let want = if i % 4 == 0 && i >= 8 { blue } else { before };
            assert_eq!(pixel, want, "{i}, bloom {bloom}");
        }
    }
}

/// A renderer made anew, given a whole frame (what the client sends after
/// `InputEvent::SurfaceLost`), draws the same picture as the one before it, here on the same
/// device. Losing the device itself, and a new one drawing again, is the host's test
/// (`host/headless.rs`).
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_new_renderer_draws_a_whole_frame_as_the_old_one_did() {
    let Some(gpu) = gpu() else { return };
    let whole = frame();
    let before = picture(&gpu, std::slice::from_ref(&whole));
    assert_eq!(picture(&gpu, &[whole]), before);
}

/// A free glyph of solid red ink turned a sixth of a turn over a black map of 16 by 16 pixels:
/// its edges lie off the pixel grid.
fn turned_glyph() -> Frame {
    let mut frame = painted([16; 2], |_, _| BLACK);
    let (sin, cos) = std::f32::consts::FRAC_PI_6.sin_cos();
    frame.glyphs.instances = Some(vec![GlyphInstance {
        min: [4.0; 2],
        max: [12.0; 2],
        turn: [cos, sin],
        ..glyph([0.0; 2], [1.0, 0.0, 0.0, 1.0])[0]
    }]);
    frame
}

/// With multisampling off a pixel is the turned glyph's or the map's, wholly; with two or four
/// samples some edge pixel is part of each.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn multisampling_off_draws_whole_pixels_and_more_samples_part_ones() {
    let Some(gpu) = gpu() else { return };
    let mut frame = turned_glyph();
    let offered = Renderer::new(&gpu, OFFSCREEN_FORMAT).info().multisampling;
    for multisampling in offered {
        frame.multisampling = multisampling;
        let shown = fresh(&gpu, &frame, [16; 2]);
        let parts = shown.iter().filter(|p| ![RED, BLACK].contains(p)).count();
        assert!(
            shown.contains(&RED),
            "{multisampling:?}: the glyph is drawn"
        );
        if multisampling == Multisampling::Off {
            assert_eq!(parts, 0, "Off: every pixel whole");
        } else {
            assert!(parts > 0, "{multisampling:?}: an edge pixel in part");
        }
    }
}

/// A change of multisampling between frames draws what a renderer made for it draws, with
/// bloom and without: the scene's target and pipelines are made anew.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_change_of_multisampling_draws_as_a_new_renderer_does() {
    let Some(gpu) = gpu() else { return };
    let mut renderer = Renderer::new(&gpu, OFFSCREEN_FORMAT);
    let offered = renderer.info().multisampling;
    assert!(offered.contains(&Multisampling::Off) && offered.contains(&Multisampling::Four));
    let mut frame = turned_glyph();
    for bloom in [false, true] {
        frame.post.bloom = bloom;
        for multisampling in [Multisampling::Off, Multisampling::Four, Multisampling::Two] {
            frame.multisampling = multisampling;
            renderer.take(&mut frame.clone());
            let shown = drawn(&gpu, &mut renderer, [16; 2]);
            let want = fresh(&gpu, &frame, [16; 2]);
            assert_eq!(shown, want, "{multisampling:?}, bloom {bloom}");
        }
    }
}

/// A test's light as a grid of what the map is drawn with: `light` red, green, blue, and
/// saturation a cell (floats), `flags` the cell's flags, a byte unused, and the field light.
#[derive(Clone, Debug, Default)]
pub(super) struct LightGrid {
    pub size: [u32; 2],
    pub light: Vec<u8>,
    pub flags: Vec<u8>,
}

/// A grid with point lights: `reach` a word of bits and a word of shares (a byte a channel over
/// 128) a cell.
#[derive(Clone, Debug, Default)]
pub(super) struct LightSources {
    pub grid: LightGrid,
    pub reach: Vec<u8>,
    pub lights: Vec<PointLight>,
}

/// A test's light: basic light of a grid, or dynamic light of a grid and point lights.
#[derive(Clone, Debug)]
pub(super) enum TestLight {
    Grid(LightGrid),
    Sources(LightSources),
}

/// The painted highlights' look the tests draw with (the shipped `looks/shape_light.toml`'s, in
/// `SheenLook`'s order).
const SHEEN: [f32; ascmearc_engine::SHEEN_LOOK] = [
    0.12, 0.22, 0.3, 0.45, 0.13, 0.1, 0.1, 0.7, 0.15, 3.0, 0.75, 0.85, 0.8, 0.95, 1.5, 0.4, 1.0,
    0.5, 4.0, 0.15, 0.15, 0.7, 0.15, 3.5, 1.0, 0.25, 0.3, 0.35, 4.0, 0.35, 0.0, 0.0,
];

impl TestLight {
    /// The frame's [`Light`] and its parameters for this: the grid's light as the base light,
    /// its saturation in the flags, and the point lights as the table.
    pub(super) fn put(self, frame: &mut Frame) {
        let (grid, sources) = match self {
            Self::Grid(grid) => (grid, None),
            Self::Sources(sources) => (sources.grid.clone(), Some(sources)),
        };
        let texels = (grid.size[0] * grid.size[1]) as usize;
        let mut flags = grid.flags.clone();
        let mut base = grid.light.clone();
        for i in 0..texels {
            let alpha = i * 16 + 12..i * 16 + 16;
            let saturation = f32::from_ne_bytes(base[alpha.clone()].try_into().unwrap());
            flags[i * 4 + 1] = (saturation * 255.0).round() as u8;
            base[alpha].fill(0);
        }
        let params = &mut frame.light_params;
        *params = LightParams {
            sheen: SHEEN,
            ..LightParams::default()
        };
        let mut reach = None;
        if let Some(sources) = sources {
            let reach = reach.insert(vec![0; texels * 16]);
            for (to, from) in reach.chunks_mut(16).zip(sources.reach.chunks(8)) {
                to[..4].copy_from_slice(&from[..4]);
                to[12..].copy_from_slice(&from[4..]);
            }
            params.mode = LightMode::Dynamic;
            params.reached = sources.lights.len() as u32;
            params.lights = sources.lights;
        }
        frame.light = Some(Light {
            size: grid.size,
            margin: 1,
            flags,
            cells: Some(LightCells {
                base,
                reach,
                ..LightCells::default()
            }),
        });
    }
}

/// Flat light of `level` on every cell of a map of `cells`, as walls (lit and opaque, so each
/// cell takes its own light), with the shader's margin of one cell around it.
fn light(cells: [u32; 2], level: f32) -> TestLight {
    let size = cells.map(|side| side + 2);
    let texels = (size[0] * size[1]) as usize;
    TestLight::Grid(LightGrid {
        size,
        light: [level, level, level, 1.0]
            .map(f32::to_ne_bytes)
            .concat()
            .repeat(texels),
        flags: [1 | 2, 128, 0, 0].repeat(texels),
    })
}

/// A row of four open cells of four pixels, white backgrounds with no ink, lit but in no light
/// of the grid's: what dynamic light's point sources light alone (`lighting.wgsl`).
fn open_row(light: TestLight) -> Frame {
    let mut frame = frame();
    let empty = Bitmap {
        size: [8, 4],
        pixels: vec![0; 32],
    };
    frame.atlas = Some(Atlas {
        crisp: empty.clone(),
        smooth: empty.clone(),
        sdf: empty,
        chars: Vec::new(),
    });
    frame.map.params.cell_size = [4.0; 2];
    frame.map.params.grid_size = [4, 1];
    frame.map.params.clip_max = [16.0, 4.0];
    frame.map.cells = Some(Cells {
        size: [4, 1],
        glyphs: vec![0; 16],
        fg: BLACK.repeat(4),
        bg: WHITE.repeat(4),
        anims: vec![0; 16],
        ground: Vec::new(),
        shiny: Vec::new(),
    });
    light.put(&mut frame);
    frame
}

/// The grid's part for [`open_row`]: dark, every cell lit and open, with the margin.
fn dark_open_grid() -> LightGrid {
    let texels = 6 * 3;
    LightGrid {
        size: [6, 3],
        light: [0.0, 0.0, 0.0, 1.0f32]
            .map(f32::to_ne_bytes)
            .concat()
            .repeat(texels),
        flags: [1, 128, 0, 0].repeat(texels),
    }
}

/// Ground in sight, at the least light an eye sees by, beside ground remembered: drawn as that is
/// at their side, whole a cell and a half in, and never brighter than whole; beside a cell never
/// seen it stays whole. So do the blood on it and the weather's air over it, but no smoke. By the
/// sky's light, from dusk on, it stays whole.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn the_ground_in_sight_fades_into_the_ground_remembered() {
    let Some(gpu) = gpu() else { return };
    // `ui::remembered` of white, and of the blood.
    const PAST: u8 = 89;
    const BLOOD: [u8; 4] = [200, 0, 0, 255];
    const BLOOD_PAST: [u8; 4] = [42, 7, 7, 255];
    let row_in = |light: f32, last: u8, ground: Vec<u8>, air: Option<u16>| {
        let mut grid = dark_open_grid();
        grid.light = [light, light, light, 1.0]
            .map(f32::to_ne_bytes)
            .concat()
            .repeat(18);
        grid.flags = vec![0; 4 * 18];
        for (i, flags) in [1, 1, 1, last].into_iter().enumerate() {
            grid.flags[4 * (7 + i)] = flags;
        }
        let mut frame = open_row(TestLight::Grid(grid));
        let cells = frame.map.cells.as_mut().unwrap();
        cells.bg[12..15].fill(PAST);
        cells.ground = ground;
        if let Some(word) = air {
            frame.map.params.air_dim = 1.0;
            frame.solid = Some(ascmearc_engine::Solid {
                size: [6, 3],
                before: [1; 2],
                cells: vec![0; 18],
                air: vec![255; 18],
                air_spread: vec![word; 18],
                ..Default::default()
            });
        }
        let shown = fresh(&gpu, &frame, [16, 4]);
        shown[16..32].iter().map(|p| p[0]).collect::<Vec<_>>()
    };
    let row = |light, last, ground| row_in(light, last, ground, None);
    let (unseen, faded) = (row(0.157, 0, Vec::new()), row(0.157, 16, Vec::new()));
    assert!(unseen[..12].iter().all(|&p| p == unseen[0]), "{unseen:?}");
    assert_eq!(faded[..6], unseen[..6]);
    assert!(faded[..12].is_sorted_by(|a, b| a >= b), "{faded:?}");
    assert!(faded[11].abs_diff(PAST) <= 4, "{faded:?}");
    assert_eq!(faded[12..], [PAST; 4]);
    let stains = [BLOOD, BLOOD, BLOOD, BLOOD_PAST];
    let bloody = row(
        0.157,
        16,
        stains.map(|s| [[0; 4], [0; 4], s].concat()).concat(),
    );
    assert!(bloody[11].abs_diff(bloody[12]) <= 4, "{bloody:?}");
    let [snowy, smoky] =
        [ascmearc_engine::AIR_WEATHER, 0].map(|word| row_in(0.157, 16, Vec::new(), Some(word))[11]);
    assert!(snowy.abs_diff(PAST) <= 4, "{snowy}");
    assert!(smoky < PAST - 20, "{smoky}");
    for light in [0.2, 1.0] {
        let [unseen, beside] = [0, 16].map(|last| row(light, last, Vec::new()));
        assert_eq!(beside[..12], unseen[..12], "in a light of {light}");
    }
}

/// Dynamic light with no point source draws what basic light draws, pixel for pixel.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn dynamic_light_without_sources_is_basic_light() {
    let Some(gpu) = gpu() else { return };
    let grid = dark_open_grid();
    let sources = LightSources {
        grid: grid.clone(),
        reach: vec![0; 6 * 3 * 8],
        ..LightSources::default()
    };
    let size = [16, 4];
    let basic = fresh(&gpu, &open_row(TestLight::Grid(grid)), size);
    assert_eq!(
        fresh(&gpu, &open_row(TestLight::Sources(sources)), size),
        basic
    );
}

/// Dynamic light's 2D shadows: a wall the player knows between a point light and a pixel keeps
/// its light off the pixel, though the game lets it reach the cell.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_wall_between_shadows_a_point_light() {
    let Some(gpu) = gpu() else { return };
    // The light in the map's first cell reaches all four in the game, but the second is a wall
    // the player knows (lit, opaque, and blocking: 1 | 2 | 8).
    let mut reach = vec![0u8; 6 * 3 * 8];
    for x in 1..=4 {
        let i = (6 + x) * 8;
        reach[i..i + 4].copy_from_slice(&1u32.to_ne_bytes());
        reach[i + 4..i + 8].copy_from_slice(&u32::from_le_bytes([128; 4]).to_ne_bytes());
    }
    let mut grid = dark_open_grid();
    grid.flags[(6 + 2) * 4] = 1 | 2 | 8;
    let light = PointLight {
        at: [1.5, 1.5],
        reach2: 30.0,
        soft: false,
        rgb: [1.0; 3],
        ..PointLight::default()
    };
    let sources = LightSources {
        grid,
        reach,
        lights: vec![light],
    };
    let mut renderer = Renderer::new(&gpu, OFFSCREEN_FORMAT);
    renderer.take(&mut open_row(TestLight::Sources(sources)));
    let row: Vec<u8> = drawn(&gpu, &mut renderer, [16, 4])[16..32]
        .iter()
        .map(|p| p[0])
        .collect();
    // Lit before the wall, per pixel; the wall takes the light flat, as at its centre (the
    // compose pass sums the table's lights on walls); dark behind it: the readability floor,
    // 97 in sRGB.
    assert!(row[..4].iter().all(|&p| p > 200), "{row:?}");
    assert!(
        row[4] > 200 && row[4..8].iter().all(|&p| p == row[4]),
        "{row:?}"
    );
    assert!(row[8..].iter().all(|&p| p == 97), "{row:?}");
}

/// Dynamic light's creature shadows: a creature the player has noticed (its cell flagged, 64)
/// between a point light and a pixel keeps part of the light off the pixel, most right behind
/// it; its own cell and the cells before it are lit whole, and without creature shadows all are.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_creature_shades_a_point_light_per_pixel() {
    let Some(gpu) = gpu() else { return };
    let mut reach = vec![0u8; 6 * 3 * 8];
    for x in 1..=4 {
        let i = (6 + x) * 8;
        reach[i..i + 4].copy_from_slice(&1u32.to_ne_bytes());
        reach[i + 4..i + 8].copy_from_slice(&u32::from_le_bytes([128; 4]).to_ne_bytes());
    }
    let mut grid = dark_open_grid();
    grid.flags[(6 + 2) * 4] = 1 | 64;
    let sources = LightSources {
        grid,
        reach,
        lights: vec![PointLight {
            at: [1.5, 1.5],
            reach2: 400.0,
            rgb: [0.5; 3],
            ..PointLight::default()
        }],
    };
    let row = |shadows: Option<CreatureShadows>| -> Vec<u8> {
        let mut frame = open_row(TestLight::Sources(sources.clone()));
        frame.light_params.shadows = shadows;
        fresh(&gpu, &frame, [16, 4])[16..32]
            .iter()
            .map(|p| p[0])
            .collect()
    };
    let whole = row(None);
    let shaded = row(Some(CreatureShadows {
        keep: 0.4,
        reach: 3.0,
    }));
    assert_eq!(
        shaded[..8],
        whole[..8],
        "before the creature, and its own cell"
    );
    for x in 8..16 {
        assert!(
            shaded[x] < whole[x],
            "pixel {x}: {shaded:?} against {whole:?}"
        );
    }
    assert!(shaded[8] < shaded[15], "least right behind it: {shaded:?}");
}

/// A point light in the first cell lights the row per pixel, brighter toward it inside each
/// cell, and nothing on a cell its reach leaves out.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_point_light_lights_each_pixel_by_its_distance() {
    let Some(gpu) = gpu() else { return };
    // Bit 0 and a share of 1 (128) in every channel on the map's first three cells; none on the
    // fourth. The light grid has a margin of one cell: the map's cell x is its x + 1.
    let mut reach = vec![0u8; 6 * 3 * 8];
    for x in 1..=3 {
        let i = (6 + x) * 8;
        reach[i..i + 4].copy_from_slice(&1u32.to_ne_bytes());
        reach[i + 4..i + 8].copy_from_slice(&u32::from_le_bytes([128; 4]).to_ne_bytes());
    }
    let light = PointLight {
        at: [1.5, 1.5],
        reach2: 20.0,
        soft: false,
        rgb: [1.0; 3],
        ..PointLight::default()
    };
    let sources = LightSources {
        grid: dark_open_grid(),
        reach,
        lights: vec![light],
    };
    let mut renderer = Renderer::new(&gpu, OFFSCREEN_FORMAT);
    renderer.take(&mut open_row(TestLight::Sources(sources)));
    let size = [16, 4];
    let row: Vec<u8> = drawn(&gpu, &mut renderer, size)[16..32]
        .iter()
        .map(|p| p[0])
        .collect();
    // Each pixel as the shader has it, worked out here: the light sits on pixel 2's left edge
    // (pixels 1 and 2 are as far from it, but 1 leans toward the margin, which it does not
    // reach), and the pixel row (frac 0.375 down) leans an eighth toward the margin row above.
    // A software rasterizer's last bit can round a pixel whose exact value is at a half (pixel
    // 3 is 241.53, pixel 11 181.54) the other way: one step either side.
    let expected: Vec<u8> = (0..16)
        .map(|x| {
            let fx = ((x % 4) as f32 + 0.5) / 4.0;
            let (g, a) = (x / 4 + 1, (fx - 0.5).abs());
            let next = if fx < 0.5 { g - 1 } else { g + 1 };
            let reached = |gx: usize| f32::from(u8::from((1..=3).contains(&gx)));
            let weight = 0.875 * ((1.0 - a) * reached(g) + a * reached(next));
            let d = [g as f32 + fx - 1.5, 1.375 - 1.5];
            let falloff = (20.0 - d[0] * d[0] - d[1] * d[1]).max(0.0) / 20.0;
            srgb(0.12 + 0.88 * falloff * weight)
        })
        .collect();
    for (x, (&got, &want)) in row.iter().zip(&expected).enumerate() {
        assert!(
            got.abs_diff(want) <= 1,
            "pixel {x}: {row:?}, not {expected:?}"
        );
    }
    // Brightest by the light, then falling off pixel by pixel, inside each cell too.
    // Pixels 2 and 3 are 0.6 of a step apart: equal or one apart.
    assert!(
        row[0] < row[1] && row[1] < row[2] && row[2] >= row[3],
        "{row:?}"
    );
    for x in 3..14 {
        assert!(row[x] > row[x + 1], "pixel {x}: {row:?}");
    }
    // The fourth cell is left out of its reach: the light fades out over its near half, as the
    // grid's light does between cells, and its far half is dark (the readability floor alone:
    // 0.12 of white, 97 in sRGB).
    assert_eq!(row[14..], [97, 97], "{row:?}");
}

/// A frame of three by two cells (the first's two by two, and a third column of red ink) in
/// half light.
fn wider() -> Frame {
    let mut wider = frame();
    let map = &mut wider.map;
    map.params.grid_size = [3, 2];
    map.params.clip_max = [6.0, 4.0];
    map.cells = Some(Cells {
        size: [3, 2],
        glyphs: [
            [1, 0, 0, 0],
            [0; 4],
            [1, 0, 0, 0],
            [0; 4],
            [0; 4],
            [1, 0, 0, 0],
        ]
        .concat(),
        fg: [RED, BLACK, RED, BLACK, BLACK, RED].concat(),
        bg: [BLACK, GREEN, BLACK, BLACK, BLACK, BLACK].concat(),
        anims: vec![0; 24],
        ground: Vec::new(),
        shiny: Vec::new(),
    });
    light([3, 2], 0.5).put(&mut wider);
    wider
}

/// What a new renderer given `frame` alone draws at `size`.
pub(super) fn fresh(gpu: &Gpu, frame: &Frame, size: [u32; 2]) -> Vec<[u8; 4]> {
    let mut renderer = Renderer::new(gpu, OFFSCREEN_FORMAT);
    renderer.take(&mut frame.clone());
    drawn(gpu, &mut renderer, size)
}

/// A resize reallocates: one renderer drawn at another size (its multisampled target, the
/// screen, bloom's targets, and the frosts' made anew), and given cells and light of another
/// size mid-run (its textures and the bind groups that name them made anew), draws what a new
/// renderer draws, with bloom and a frost and without.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_resize_reallocates() {
    let Some(gpu) = gpu() else { return };
    let glass = frost([1.0, 1.0], [5.0, 3.0], 1.0, [0.0, 0.0, 1.0, 0.3]);
    for (bloom, frosts) in [(true, false), (false, false), (true, true), (false, true)] {
        let frosts = if frosts { vec![glass] } else { Vec::new() };
        let mut first = frame();
        light([2, 2], 1.0).put(&mut first);
        first.glyphs.instances = Some(glyph([0.0, 2.0], [4.0, 4.0, 4.0, 1.0]));
        first.post.bloom = bloom;
        first.post.frosts = frosts.clone();
        let mut next = wider();
        next.glyphs.instances = first.glyphs.instances.clone();
        next.post.bloom = bloom;
        next.post.frosts = frosts;

        let mut renderer = Renderer::new(&gpu, OFFSCREEN_FORMAT);
        renderer.take(&mut first.clone());
        for size in [[4, 4], [6, 4], [4, 4]] {
            let shown = drawn(&gpu, &mut renderer, size);
            assert_eq!(shown, fresh(&gpu, &first, size), "{size:?}, bloom {bloom}");
        }
        renderer.take(&mut next.clone());
        for size in [[4, 4], [6, 4]] {
            let shown = drawn(&gpu, &mut renderer, size);
            assert_eq!(shown, fresh(&gpu, &next, size), "{size:?}, bloom {bloom}");
        }
        // The new cells and light are drawn: the third column's ink, in half light.
        let shown = drawn(&gpu, &mut renderer, [6, 4]);
        let third = shown[4];
        assert!(third[0] > 0 && third[0] < 255, "{third:?}");
    }
    // The screen made anew at another size for bloom alone: the frosts' targets with it, so
    // the next frost reads the new screen, not the old.
    let mut frosted = wider();
    frosted.post.bloom = true;
    frosted.post.frosts = vec![glass];
    let mut bloomed = frosted.clone();
    bloomed.post.frosts.clear();
    let mut renderer = Renderer::new(&gpu, OFFSCREEN_FORMAT);
    renderer.take(&mut frosted.clone());
    drawn(&gpu, &mut renderer, [4, 4]);
    renderer.take(&mut bloomed);
    drawn(&gpu, &mut renderer, [6, 4]);
    renderer.take(&mut frosted.clone());
    let shown = drawn(&gpu, &mut renderer, [6, 4]);
    assert_eq!(shown, fresh(&gpu, &frosted, [6, 4]));
}

/// Bind groups are made only for what was made anew: none on the frames of a walk, whose cells,
/// light, solid cells, and sun change but keep their sizes; all of them at another size.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_walk_makes_no_bind_group() {
    let Some(gpu) = gpu() else { return };
    let step = |i: u32| {
        let mut frame = frame();
        light([2, 2], i as f32 / 4.0).put(&mut frame);
        frame.solid = Some(Solid {
            size: [4, 4],
            cells: vec![0; 16],
            ..Solid::default()
        });
        let sky = &mut frame.light_params.sky;
        (sky.step, sky.length) = ([1.0, i as f32], 1.0);
        frame.light_params.shadows = Some(Default::default());
        frame
    };
    let mut renderer = Renderer::new(&gpu, OFFSCREEN_FORMAT);
    renderer.take(&mut step(0));
    drawn(&gpu, &mut renderer, [4, 4]);
    let first = renderer.groups.clone();
    for i in 1..4 {
        renderer.take(&mut step(i));
        drawn(&gpu, &mut renderer, [4, 4]);
        assert_eq!(renderer.groups, first, "step {i}");
    }
    drawn(&gpu, &mut renderer, [6, 4]);
    assert_ne!(renderer.groups, first);
}

/// The exposure's measure averaged down by `reduce`: a screen of white whose left part is a little
/// overbright, at sizes whose quarter is past `bloom::REDUCED` a side (260x140: two reduce passes;
/// 65x37, odd: one), dims the white by the target of the true overbright mean, within the 8-bit
/// readback and the filtering.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn the_exposure_measures_the_mean_of_the_whole_screen() {
    let Some(gpu) = gpu() else { return };
    const OVER: f32 = 0.002;
    for (size, glow) in [([260, 140], 130), ([65, 37], 32)] {
        let quarter = size.map(|side: u32| side.div_ceil(4));
        assert!(!bloom::reduced_sizes(quarter).is_empty(), "{size:?}");
        let [width, height] = size;
        // White cells of two pixels over the whole screen, and the left `glow` columns covered
        // by glyphs of solid ink a little over white.
        let cells = size.map(|side| side.div_ceil(2));
        let count = (cells[0] * cells[1]) as usize;
        let clip = size.map(|side| side as f32);
        let mut white = frame();
        white.map = Console {
            params: ConsoleParams {
                clip_max: clip,
                grid_size: cells,
                ..console().params
            },
            cells: Some(Cells {
                size: cells,
                glyphs: vec![0; count * 4],
                fg: BLACK.repeat(count),
                bg: WHITE.repeat(count),
                anims: vec![0; count * 4],
                ground: Vec::new(),
                shiny: Vec::new(),
            }),
        };
        let ink = [1.0 + OVER, 1.0 + OVER, 1.0 + OVER, 1.0];
        white.glyphs.instances = Some(
            (0..cells[1])
                .flat_map(|y| (0..glow / 2).map(move |x| [x * 2, y * 2]))
                .flat_map(|[x, y]| glyph([x as f32, y as f32], ink))
                .collect(),
        );
        white.post.bloom = true;
        let shown = fresh(&gpu, &white, size);

        let mean = OVER * glow as f32 / width as f32;
        let expected = exposure::target(mean);
        assert!(expected > exposure::EXPOSURE_MIN + 0.05 && expected < 0.95);
        // The white at the right edge, far from the glow, back in linear colour.
        let pixel = shown[(height / 2 * width + width - 1) as usize];
        let srgb = f32::from(pixel[0]) / 255.0;
        let dim = ((srgb + 0.055) / 1.055).powf(2.4);
        // The mean that dim stands for, within 4 % of the true one: a part of the screen left
        // out of the measure would be far more.
        let measured = exposure::EXPOSURE_FLOOR + (1.0 - dim) / exposure::EXPOSURE_STRENGTH;
        assert!(
            (measured - mean).abs() < 0.04 * mean,
            "{size:?}: {dim} for {expected}, a mean of {measured} for {mean}"
        );
    }
}

/// The side of a slot of the morph tests' atlas, in pixels and in texels of every bitmap.
const SLOT: u32 = 8;

/// The morph tests' atlas, three slots in a row: none, an upright stroke of ink three texels
/// wide left of the slot's middle (columns 1 to 3), and one right of it (columns 4 to 6).
fn inked(slot: u32, x: u32, _: u32) -> bool {
    match slot {
        1 => (1..4).contains(&x),
        2 => (4..7).contains(&x),
        _ => false,
    }
}

/// The distance field of the slots above, as `frontend::Atlas::sdf` has it: from each texel
/// to the nearest texel of the other kind in its slot.
fn distances() -> Vec<u8> {
    let texels = || (0..SLOT).flat_map(|y| (0..SLOT).map(move |x| (x, y)));
    (0..SLOT)
        .flat_map(|y| (0..3 * SLOT).map(move |x| (x / SLOT, x % SLOT, y)))
        .map(|(slot, x, y)| {
            let inside = inked(slot, x, y);
            let nearest = texels()
                .filter(|&(ox, oy)| inked(slot, ox, oy) != inside)
                .map(|(ox, oy)| (ox.abs_diff(x).pow(2) + oy.abs_diff(y).pow(2)) as f32)
                .fold(f32::INFINITY, f32::min)
                .sqrt();
            let d = if inside { -nearest } else { nearest };
            let level = SDF_EDGE - d / (SDF_RANGE * SLOT as f32);
            (level.clamp(0.0, 1.0) * 255.0).round() as u8
        })
        .collect()
}

/// A frame of one free glyph over a target of one slot: `slot`, with `morph` (the second slot
/// and the blend) when it morphs, `crisp` or read from the smooth atlas.
fn morph_frame(slot: u32, morph: Option<(u32, f32)>, crisp: bool) -> Frame {
    let size = [3 * SLOT, SLOT];
    let coverage: Vec<u8> = (0..SLOT)
        .flat_map(|y| (0..3 * SLOT).map(move |x| inked(x / SLOT, x % SLOT, y)))
        .map(|ink| if ink { 255 } else { 0 })
        .collect();
    let bitmap = |pixels: Vec<u8>| Bitmap { size, pixels };
    let mut frame = Frame {
        atlas: Some(Atlas {
            crisp: bitmap(coverage.clone()),
            smooth: bitmap(coverage),
            sdf: bitmap(distances()),
            chars: Vec::new(),
        }),
        ..Frame::default()
    };
    let side = SLOT as f32;
    frame.map.params = ConsoleParams {
        cell_size: [side; 2],
        clip_max: [side; 2],
        atlas_columns: 3,
        supersample: 1,
        sdf_cell: [side; 2],
        sdf_scale: 1.0,
        ..ConsoleParams::default()
    };
    let flags = if crisp { GLYPH_CRISP } else { 0 } | morph.map_or(0, |_| GLYPH_MORPH);
    let glyph = GlyphInstance {
        max: [side; 2],
        turn: [1.0, 0.0],
        color: [1.0; 4],
        glyph: [slot, flags, 0, 0],
        morph: morph.map_or([0; 2], |(other, t)| [other, t.to_bits()]),
        ..GlyphInstance::default()
    };
    frame.glyphs.instances = Some(vec![glyph]);
    frame
}

/// The frame above, drawn: the red of each pixel, row by row.
fn morph_picture(gpu: &Gpu, slot: u32, morph: Option<(u32, f32)>, crisp: bool) -> Vec<u8> {
    let mut renderer = Renderer::new(gpu, OFFSCREEN_FORMAT);
    renderer.take(&mut morph_frame(slot, morph, crisp));
    let picture = drawn(gpu, &mut renderer, [SLOT; 2]);
    picture.iter().map(|pixel| pixel[0]).collect()
}

/// The ends of a morph are its two glyphs, drawn exactly as glyphs that do not morph are:
/// nothing of the distance field shows at a blend of 0 or of 1.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_morph_begins_as_the_one_glyph_and_ends_as_the_other_exactly() {
    let Some(gpu) = gpu() else { return };
    for crisp in [true, false] {
        let first = morph_picture(&gpu, 1, None, crisp);
        let second = morph_picture(&gpu, 2, None, crisp);
        assert_ne!(first, second);
        assert!(first.contains(&255) && first.contains(&0));
        assert_eq!(morph_picture(&gpu, 1, Some((2, 0.0)), crisp), first);
        assert_eq!(morph_picture(&gpu, 1, Some((2, 1.0)), crisp), second);
        // Past its ends it stays there.
        assert_eq!(morph_picture(&gpu, 1, Some((2, -3.0)), crisp), first);
        assert_eq!(morph_picture(&gpu, 1, Some((2, 7.0)), crisp), second);
    }
}

/// Halfway, a morph is a shape between the two, not the two faded over each other: the
/// stroke stands halfway between where the two glyphs have it. About where the two strokes
/// meet there is ink, and their far sides are bare; a cross-fade is half ink over both.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_morph_halfway_is_a_shape_between_the_two() {
    let Some(gpu) = gpu() else { return };
    let half = morph_picture(&gpu, 1, Some((2, 0.5)), false);
    for row in half.chunks(SLOT as usize) {
        assert!(row[2..6].iter().all(|&v| v > 200), "the middle: {row:?}");
        assert_eq!((row[0], row[1], row[6], row[7]), (0, 0, 0, 0), "{row:?}");
        assert_eq!(
            (row[2], row[3]),
            (row[5], row[4]),
            "the same either way: {row:?}"
        );
    }
    // And it moves there by degrees: nearer the first glyph, more of the first's far side.
    let early = morph_picture(&gpu, 1, Some((2, 0.3)), false);
    let late = morph_picture(&gpu, 1, Some((2, 0.7)), false);
    assert!(early[1] > 0 && late[1] == 0, "{} {}", early[1], late[1]);
    assert!(late[6] > 0 && early[6] == 0, "{} {}", late[6], early[6]);
}

/// A glyph the snow does not bury (255, left as it is; 0, standing in it) that is too light for
/// the snow turns dark in its own hue, so a way in or a mountain reads on the white; a
/// dark one keeps its colour.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_pale_glyph_on_snow_turns_dark() {
    let Some(gpu) = gpu() else { return };
    let mut snowy = frame();
    light([2, 2], 1.0).put(&mut snowy);
    snowy.map.params.snow_color = [1.0; 3];
    snowy.map.params.snow_shade = [1.0; 3];
    let cells = snowy.map.cells.as_mut().unwrap();
    // Under half a metre of snow: pale ink top left, left as it is; red ink bottom left, left
    // as it is; pale ink bottom right, standing in it.
    const PALE: [u8; 4] = [255, 230, 160, 255];
    cells.glyphs[8] = 1;
    cells.glyphs[12] = 1;
    cells.fg = [PALE, BLACK, RED, PALE].concat();
    let mut ground = [[255, 255, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]; 4];
    ground[3][1] = 0;
    cells.ground = ground.concat();
    let shown = fresh(&gpu, &snowy, SIZE);
    for (x, y) in [(0, 0), (2, 3)] {
        let pale = at(&shown, x, y);
        assert!(
            pale[0] < 128 && pale[0] > pale[2],
            "({x}, {y}) dark in its hue: {pale:?}"
        );
    }
    let red = at(&shown, 0, 2);
    assert!(red[0] > 200 && red[1] < 60, "red stays red: {red:?}");
}
