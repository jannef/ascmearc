//! The renderer on a real device, drawing small frames made by hand into an [`Offscreen`] (no
//! window), on the one device the crate's tests share (`test_gpu.rs`, which also says what
//! happens where there is no adapter; the shaders are still compiled there, `shaders.rs`).

use super::test_gpu::SharedGpu;
use super::*;
use crate::frontend::{
    Atlas, Bitmap, Cells, Console, ConsoleParams, Falloff, FreeGlyphParams, Frost, GLYPH_CRISP,
    GLYPH_MORPH, GlyphVertex, Light, LightGrid, LightSources, PointLight, Rect, SDF_EDGE,
    SDF_RANGE, Tint,
};

const SIZE: [u32; 2] = [4, 4];
const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const BLACK: [u8; 4] = [0, 0, 0, 255];
const WHITE: [u8; 4] = [255, 255, 255, 255];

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

/// A first frame: everything a host needs, the console above as the map (also the frame of
/// the host's lost-device test, `host/headless.rs`).
pub(crate) fn frame() -> Frame {
    let bitmap = Bitmap {
        size: [4, 2],
        pixels: [0, 0, 255, 255].repeat(2),
    };
    let mut frame = Frame {
        atlas: Some(Atlas {
            crisp: bitmap.clone(),
            smooth: bitmap.clone(),
            sdf: bitmap,
        }),
        map: console(),
        ..Frame::default()
    };
    frame.glyphs.params = FreeGlyphParams {
        clip_max: [4.0; 2],
        cell_size: [2.0; 2],
        atlas_columns: 2,
        supersample: 1,
        ..FreeGlyphParams::default()
    };
    frame
}

/// A free glyph of solid ink over the cell whose top-left corner is `at`.
fn glyph(at: [f32; 2], color: [f32; 4]) -> Vec<GlyphVertex> {
    [[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0]]
        .map(|local: [f32; 2]| GlyphVertex {
            position: [at[0] + local[0], at[1] + local[1]],
            local,
            color,
            glyph: [1, GLYPH_CRISP, 0, 0],
            ..GlyphVertex::default()
        })
        .to_vec()
}

/// Takes the frames in order and draws the last: the picture's pixels, row by row.
fn picture(gpu: &Gpu, frames: &[Frame]) -> Vec<[u8; 4]> {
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
fn drawn(gpu: &Gpu, renderer: &mut Renderer, size: [u32; 2]) -> Vec<[u8; 4]> {
    let target = Offscreen::new(gpu, size);
    renderer.draw(target.view(), size);
    let pixels = target.read(gpu).unwrap();
    pixels.as_chunks::<4>().0.to_vec()
}

/// The pixel at (x, y), y down.
fn at(picture: &[[u8; 4]], x: usize, y: usize) -> [u8; 4] {
    picture[y * SIZE[0] as usize + x]
}

#[test]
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
fn the_layers_lie_in_order() {
    let Some(gpu) = gpu() else { return };
    // A free glyph over the map's bottom-left cell, in pixels with y down.
    let mut first = frame();
    first.glyphs.vertices = Some(glyph([0.0, 2.0], [1.0; 4]));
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
fn what_a_frame_does_not_carry_stays_as_it_was() {
    let Some(gpu) = gpu() else { return };
    let mut first = frame();
    first.glyphs.vertices = Some(glyph([2.0, 2.0], [1.0; 4]));
    let whole = picture(&gpu, std::slice::from_ref(&first));
    // The next frame carries the parameters alone.
    let mut next = first.clone();
    next.atlas = None;
    next.map.cells = None;
    next.glyphs.vertices = None;
    assert_eq!(picture(&gpu, &[first.clone(), next.clone()]), whole);
    // And a frame with an empty list of quads draws none.
    next.glyphs.vertices = Some(Vec::new());
    assert_eq!(
        picture(&gpu, &[first.clone(), next]),
        picture(&gpu, &[frame()])
    );
}

#[test]
fn bloom_adds_a_halo_to_what_is_overbright_and_changes_nothing_else() {
    let Some(gpu) = gpu() else { return };
    let mut first = frame();
    first.glyphs.vertices = Some(glyph([0.0, 2.0], [1.0; 4]));
    let plain = picture(&gpu, std::slice::from_ref(&first));
    // Nothing is brighter than white: with bloom the picture is the same.
    first.post.bloom = true;
    assert_eq!(picture(&gpu, std::slice::from_ref(&first)), plain);
    // A glyph four times white lights the black beside it.
    first.glyphs.vertices = Some(glyph([0.0, 2.0], [4.0, 4.0, 4.0, 1.0]));
    let glowing = picture(&gpu, &[first]);
    assert_eq!(at(&glowing, 0, 3), WHITE);
    assert!(at(&glowing, 2, 3)[0] > 0, "{:?}", at(&glowing, 2, 3));
}

/// Eye adaptation (#2257): a frame much of whose screen is overbright dims the rest (the red
/// cell), at once with no time since the last frame drawn; dark frames after it bring the
/// exposure back, slowly, to exactly 1. The UI is drawn over all of it, never dimmed.
#[test]
fn a_bright_flash_dims_the_rest_and_dark_frames_bring_it_back() {
    let Some(gpu) = gpu() else { return };
    let mut dark = frame();
    dark.post.bloom = true;
    let plain = picture(&gpu, std::slice::from_ref(&dark));
    assert_eq!(at(&plain, 0, 0), RED);
    let mut bright = dark.clone();
    bright.glyphs.vertices = Some(glyph([0.0, 2.0], [4.0, 4.0, 4.0, 1.0]));

    let mut renderer = Renderer::new(&gpu, OFFSCREEN_FORMAT);
    renderer.take(&mut bright.clone());
    let red = |picture: &[[u8; 4]]| at(picture, 0, 0)[0];
    let first = shown(&gpu, &mut renderer);
    let flash = red(&first);
    // A quarter of the screen four times white: the deepest dip, to `EXPOSURE_MIN` (0.3,
    // about 150 in sRGB), though the halos add a little back.
    assert!(flash < 200, "{flash}");
    // The flash itself is not dimmed.
    assert_eq!(at(&first, 0, 3), WHITE);

    // Dark frames, a sixtieth of a second apart: the halos are gone at once, but the dip comes
    // back slowly, frame by frame.
    let mut step = |time: f32| {
        let mut next = dark.clone();
        next.map.params.time = time;
        next.glyphs.vertices = Some(Vec::new());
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
fn bloom_turned_on_again_starts_from_no_dip() {
    let Some(gpu) = gpu() else { return };
    let mut dark = frame();
    dark.post.bloom = true;
    dark.glyphs.vertices = Some(Vec::new());
    let plain = picture(&gpu, std::slice::from_ref(&dark));
    let mut bright = dark.clone();
    bright.glyphs.vertices = Some(glyph([0.0, 2.0], [4.0, 4.0, 4.0, 1.0]));

    let mut renderer = Renderer::new(&gpu, OFFSCREEN_FORMAT);
    renderer.take(&mut bright.clone());
    assert!(at(&shown(&gpu, &mut renderer), 0, 0)[0] < 245);
    for (n, bloom) in [(1, false), (2, true)] {
        let mut next = dark.clone();
        next.map.params.time = n as f32 / 60.0;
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
    first.glyphs.vertices = Some(glyph([0.0, 2.0], [4.0, 4.0, 4.0, 1.0]));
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
        }),
    };
    frame.glyphs.params.clip_max = clip;
    frame
}

/// A frost over the rectangle from `min` to `max`.
fn frost(min: [f32; 2], max: [f32; 2], sigma: f32, tint: [f32; 4]) -> Frost {
    Frost {
        clip: Rect { min, max },
        sigma,
        tint,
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

/// A frost across the edge between a black half and a white one blurs the edge inside its
/// clip, and leaves it sharp outside, with bloom and without.
#[test]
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
fn a_new_renderer_draws_a_whole_frame_as_the_old_one_did() {
    let Some(gpu) = gpu() else { return };
    let whole = frame();
    let before = picture(&gpu, std::slice::from_ref(&whole));
    assert_eq!(picture(&gpu, &[whole]), before);
}

/// Flat light of `level` on every cell of a map of `cells`, as walls (lit and opaque, so each
/// cell takes its own light), with the shader's margin of one cell around it.
fn light(cells: [u32; 2], level: f32) -> Light {
    let size = cells.map(|side| side + 2);
    let texels = (size[0] * size[1]) as usize;
    Light::Grid(LightGrid {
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
fn open_row(light: Light) -> Frame {
    let mut frame = frame();
    let empty = Bitmap {
        size: [8, 4],
        pixels: vec![0; 32],
    };
    frame.atlas = Some(Atlas {
        crisp: empty.clone(),
        smooth: empty.clone(),
        sdf: empty,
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
    });
    frame.light = Some(light);
    frame
}

/// Dynamic light's glyph normals: a vertical bar of white ink two pixels wide in the second
/// cell, lit from the first: the bar's side facing the light is brighter than its far side by
/// far more than the light's falloff over a pixel; in basic light the two are alike.
#[test]
fn a_stroke_is_brighter_on_the_side_facing_a_light() {
    let Some(gpu) = gpu() else { return };
    // Slot 1: ink in its columns 1 and 2. Its distance field a byte a column: a pixel outside
    // the ink 0.5 (128), inside 0.875 (223); slot 0 far from any ink.
    let bar = |ink: u8, edge: u8| Bitmap {
        size: [8, 4],
        pixels: [0, 0, 0, 0, edge, ink, ink, edge].repeat(4),
    };
    let mut reach = vec![0u8; 6 * 3 * 8];
    for x in 1..=4 {
        let i = (6 + x) * 8;
        reach[i..i + 4].copy_from_slice(&1u32.to_ne_bytes());
        reach[i + 4..i + 8].copy_from_slice(&u32::from_le_bytes([128; 4]).to_ne_bytes());
    }
    let light = PointLight {
        at: [1.5, 1.5],
        reach2: 30.0,
        soft: false,
        rgb: [0.6; 3],
        uv: 0.0,
    };
    let dynamic = Light::Sources(LightSources {
        grid: dark_open_grid(),
        reach,
        uv_tint: [0.0; 3],
        lights: vec![light],
    });
    let ink = |light: Light| {
        let mut frame = open_row(light);
        frame.atlas = Some(Atlas {
            crisp: bar(255, 0),
            smooth: bar(255, 0),
            sdf: bar(223, 128),
        });
        frame.map.params.sdf_cell = [4.0; 2];
        frame.map.params.sdf_scale = 1.0;
        let cells = frame.map.cells.as_mut().expect("cells");
        cells.glyphs[4] = 1;
        cells.fg[4..8].copy_from_slice(&WHITE);
        let mut renderer = Renderer::new(&gpu, OFFSCREEN_FORMAT);
        renderer.take(&mut frame);
        let row = drawn(&gpu, &mut renderer, [16, 4]);
        // The bar's two columns: pixels 5 and 6 of the second row.
        [i32::from(row[16 + 5][0]), i32::from(row[16 + 6][0])]
    };
    let [near, far] = ink(dynamic);
    assert!(near > far + 40, "{near} {far}");
    let mut grid = dark_open_grid();
    for texel in grid.light.chunks_mut(16) {
        texel[..12].copy_from_slice(&[0.5f32; 3].map(f32::to_ne_bytes).concat());
    }
    let [near, far] = ink(Light::Grid(grid));
    assert_eq!(near, far, "basic light leans nowhere");
}

/// A wall's strokes lean only toward the lights the game lights its face with: a bar on a wall
/// lit by a dim light on its left, its open cell on the right in no reach of the bright light
/// behind it, is brighter on its left side, never toward the light behind it.
#[test]
fn a_wall_leans_only_toward_the_lights_on_its_lit_side() {
    let Some(gpu) = gpu() else { return };
    let bar = |ink: u8, edge: u8| Bitmap {
        size: [8, 4],
        pixels: [0, 0, 0, 0, edge, ink, ink, edge].repeat(4),
    };
    // Light 0 reaches the first cell, light 1 only the fourth: the third, open and lit, is in
    // neither's reach, so the game lights the wall (the second) from the left alone.
    let mut reach = vec![0u8; 6 * 3 * 8];
    for (x, bits) in [(1, 1u32), (4, 2)] {
        let i = (6 + x) * 8;
        reach[i..i + 4].copy_from_slice(&bits.to_ne_bytes());
        reach[i + 4..i + 8].copy_from_slice(&u32::from_le_bytes([128; 4]).to_ne_bytes());
    }
    let mut grid = dark_open_grid();
    let wall = 6 + 2;
    grid.flags[wall * 4] = 1 | 2 | 8;
    grid.light[wall * 16..wall * 16 + 12]
        .copy_from_slice(&[0.5f32; 3].map(f32::to_ne_bytes).concat());
    let lamp = |x: f32, level: f32| PointLight {
        at: [x, 1.5],
        reach2: 30.0,
        soft: false,
        rgb: [level; 3],
        uv: 0.0,
    };
    let mut frame = open_row(Light::Sources(LightSources {
        grid,
        reach,
        uv_tint: [0.0; 3],
        lights: vec![lamp(1.5, 0.3), lamp(4.5, 3.0)],
    }));
    frame.atlas = Some(Atlas {
        crisp: bar(255, 0),
        smooth: bar(255, 0),
        sdf: bar(223, 128),
    });
    frame.map.params.sdf_cell = [4.0; 2];
    frame.map.params.sdf_scale = 1.0;
    let cells = frame.map.cells.as_mut().expect("cells");
    cells.glyphs[4] = 1;
    cells.fg[4..8].copy_from_slice(&WHITE);
    let mut renderer = Renderer::new(&gpu, OFFSCREEN_FORMAT);
    renderer.take(&mut frame);
    let row = drawn(&gpu, &mut renderer, [16, 4]);
    let [near, far] = [5, 6].map(|x| i32::from(row[16 + x][0]));
    assert!(near > far + 40, "{near} {far}");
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

/// Dynamic light with no point source draws what basic light draws, pixel for pixel.
#[test]
fn dynamic_light_without_sources_is_basic_light() {
    let Some(gpu) = gpu() else { return };
    let grid = dark_open_grid();
    let sources = LightSources {
        grid: grid.clone(),
        reach: vec![0; 6 * 3 * 8],
        ..LightSources::default()
    };
    let size = [16, 4];
    let basic = fresh(&gpu, &open_row(Light::Grid(grid)), size);
    assert_eq!(fresh(&gpu, &open_row(Light::Sources(sources)), size), basic);
}

/// Dynamic light's 2D shadows: a wall the player knows between a point light and a pixel keeps
/// its light off the pixel, though the game lets it reach the cell.
#[test]
fn a_wall_between_shadows_a_point_light() {
    let Some(gpu) = gpu() else { return };
    // The light in the map's first cell reaches all four in the game, but the second is a wall
    // the player knows (lit, opaque, and blocking: 1 | 2 | 8), taking no light of its own.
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
        uv: 0.0,
    };
    let sources = LightSources {
        grid,
        reach,
        uv_tint: [0.0; 3],
        lights: vec![light],
    };
    let mut renderer = Renderer::new(&gpu, OFFSCREEN_FORMAT);
    renderer.take(&mut open_row(Light::Sources(sources)));
    let row: Vec<u8> = drawn(&gpu, &mut renderer, [16, 4])[16..32]
        .iter()
        .map(|p| p[0])
        .collect();
    // Lit before the wall; the wall flat in the grid's (no) light; dark behind it: the
    // readability floor, 97 in sRGB.
    assert!(row[..4].iter().all(|&p| p > 200), "{row:?}");
    assert!(row[4..].iter().all(|&p| p == 97), "{row:?}");
}

/// A point light in the first cell lights the row per pixel, brighter toward it inside each
/// cell, and nothing on a cell its reach leaves out.
#[test]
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
        uv: 0.0,
    };
    let sources = LightSources {
        grid: dark_open_grid(),
        reach,
        uv_tint: [0.0; 3],
        lights: vec![light],
    };
    let mut renderer = Renderer::new(&gpu, OFFSCREEN_FORMAT);
    renderer.take(&mut open_row(Light::Sources(sources)));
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
    });
    wider.light = Some(light([3, 2], 0.5));
    wider.glyphs.params.clip_max = [6.0, 4.0];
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
fn a_resize_reallocates() {
    let Some(gpu) = gpu() else { return };
    let glass = frost([1.0, 1.0], [5.0, 3.0], 1.0, [0.0, 0.0, 1.0, 0.3]);
    for (bloom, frosts) in [(true, false), (false, false), (true, true), (false, true)] {
        let frosts = if frosts { vec![glass] } else { Vec::new() };
        let mut first = frame();
        first.light = Some(light([2, 2], 1.0));
        first.glyphs.vertices = Some(glyph([0.0, 2.0], [4.0, 4.0, 4.0, 1.0]));
        first.post.bloom = bloom;
        first.post.frosts = frosts.clone();
        let mut next = wider();
        next.glyphs.vertices = first.glyphs.vertices.clone();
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

/// The exposure's measure averaged down by `reduce` (#2257): a screen of white whose left part
/// is a little overbright, at sizes whose quarter is past `bloom::REDUCED` a side (260x140: two
/// reduce passes; 65x37, odd: one), dims the white by the target of the true overbright mean,
/// within the 8-bit readback and the filtering.
#[test]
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
            }),
        };
        white.glyphs.params.clip_max = clip;
        let ink = [1.0 + OVER, 1.0 + OVER, 1.0 + OVER, 1.0];
        white.glyphs.vertices = Some(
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
        }),
        ..Frame::default()
    };
    let side = SLOT as f32;
    frame.glyphs.params = FreeGlyphParams {
        clip_max: [side; 2],
        cell_size: [side; 2],
        atlas_columns: 3,
        supersample: 1,
        sdf_cell: [side; 2],
        sdf_scale: 1.0,
        ..FreeGlyphParams::default()
    };
    let flags = if crisp { GLYPH_CRISP } else { 0 } | morph.map_or(0, |_| GLYPH_MORPH);
    let vertices = [[0.0, 0.0], [side, 0.0], [side, side], [0.0, side]].map(|local| GlyphVertex {
        position: local,
        local,
        color: [1.0; 4],
        glyph: [slot, flags, 0, 0],
        morph: morph.map_or([0; 2], |(other, t)| [other, t.to_bits()]),
        ..GlyphVertex::default()
    });
    frame.glyphs.vertices = Some(vertices.to_vec());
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

/// The width of the console probe's target: a row of 16-byte texels a multiple of wgpu's row
/// alignment.
const PROBE_WIDTH: u32 = 64;

/// What the console's distance field probe (`console_probe.wgsl`) reads over the morph tests'
/// atlas, as the console's slots of `SLOT` pixels: one float a pixel, row by row,
/// [`PROBE_WIDTH`] a row, the three slots in the first `3 × SLOT`.
fn console_distances(gpu: &Gpu) -> Vec<f32> {
    const FORMAT: TextureFormat = TextureFormat::Rgba32Float;
    let side = SLOT as f32;
    let mut frame = morph_frame(0, None, false);
    frame.map.params = ConsoleParams {
        cell_size: [side; 2],
        clip_max: [3.0 * side, side],
        grid_size: [3, 1],
        atlas_columns: 3,
        supersample: 1,
        sdf_cell: [side; 2],
        sdf_scale: 1.0,
        ..ConsoleParams::default()
    };
    let mut renderer = Renderer::new(gpu, OFFSCREEN_FORMAT);
    renderer.take(&mut frame);
    let size = [PROBE_WIDTH, SLOT];
    (renderer.frame_params).write(gpu, &bytes::frame(size.map(|s| s as f32), 0.0));
    renderer.bind();

    let device = &gpu.device;
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("console probe"),
        source: wgpu::ShaderSource::Wgsl(shaders::console_probe().into()),
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("console probe"),
        bind_group_layouts: &[
            Some(&renderer.pipelines.frame_layout),
            Some(&renderer.pipelines.console_layout),
        ],
        immediate_size: 0,
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("console probe"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("fullscreen"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("sdf_probe"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: FORMAT,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    });
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("console probe"),
        size: wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = target.create_view(&Default::default());
    let row = PROBE_WIDTH * 16;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("console probe readback"),
        size: u64::from(row * SLOT),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("console probe"),
            color_attachments: &[Some(attachment(&view))],
            ..Default::default()
        });
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &renderer.frame_group, &[]);
        pass.set_bind_group(1, renderer.map.group.as_ref().unwrap(), &[]);
        pass.draw(0..3, 0..1);
    }
    encoder.copy_texture_to_buffer(
        target.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: Some(SLOT),
            },
        },
        target.size(),
    );
    gpu.queue.submit([encoder.finish()]);
    buffer.map_async(wgpu::MapMode::Read, .., |result| result.unwrap());
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let data = buffer.get_mapped_range(..).unwrap();
    (data.as_chunks::<16>().0.iter())
        .map(|texel| f32::from_ne_bytes(texel.as_chunks::<4>().0[0]))
        .collect()
}

/// The console layers bind the atlas's distance field (#2293) and read it through the free
/// glyphs' own function (`sdf.wgsl::sdf_outside`): at the centre of each texel of a slot, the
/// distance a cell's glyph reads is the field's byte there, `(SDF_EDGE - b / 255) × SDF_RANGE`
/// slot widths, in pixels of the cell.
#[test]
fn the_console_reads_the_atlas_distance_field() {
    let Some(gpu) = gpu() else { return };
    let read = console_distances(&gpu);
    let field = distances();
    let (width, probe) = (3 * SLOT as usize, PROBE_WIDTH as usize);
    for y in 0..SLOT as usize {
        for x in 0..width {
            let level = f32::from(field[y * width + x]) / 255.0;
            let wanted = (SDF_EDGE - level) * SDF_RANGE * SLOT as f32;
            let got = read[y * probe + x];
            assert!(
                (got - wanted).abs() < 0.02,
                "({x}, {y}): {got}, not {wanted}"
            );
        }
    }
    // Slot 1's stroke (columns 1 to 3) is inside, its far side outside.
    let slot = SLOT as usize;
    assert!(read[slot + 2] < 0.0 && read[slot + 7] > 0.0);
}

/// Binding the distance field changes nothing the console draws: a console over a field of
/// one texel and over a whole field is the same picture.
#[test]
fn the_console_draws_the_same_whatever_the_distance_field() {
    let Some(gpu) = gpu() else { return };
    let whole = picture(&gpu, &[frame()]);
    let mut bare = frame();
    if let Some(atlas) = &mut bare.atlas {
        atlas.sdf = Bitmap {
            size: [1, 1],
            pixels: vec![0],
        };
    }
    assert_eq!(picture(&gpu, &[bare]), whole);
}
