//! The renderer on a real device, drawing small frames made by hand into an [`Offscreen`] (no
//! window). Where the machine has no graphics adapter at all (a CI runner without even a
//! software one) these tests have nothing to run on and pass with a note; the shaders are
//! still compiled there (`shaders.rs`).

use super::*;
use crate::frontend::{
    Atlas, Bitmap, Cells, Console, ConsoleParams, FreeGlyphParams, GLYPH_CRISP, GlyphVertex, Rect,
};

const SIZE: [u32; 2] = [4, 4];
const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const BLACK: [u8; 4] = [0, 0, 0, 255];
const WHITE: [u8; 4] = [255, 255, 255, 255];

fn gpu() -> Option<Gpu> {
    Gpu::headless()
        .inspect_err(|e| eprintln!("not run: {e}"))
        .ok()
}

/// A console of two by two cells of two pixels each, over the whole target, its glyphs from
/// an atlas of two slots: slot 0 empty, slot 1 all ink. The top-left cell is red ink, the
/// top-right a green background, the bottom two nothing drawn on black.
fn console() -> Console {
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

/// A first frame: everything a host needs, the console above as the map.
fn frame() -> Frame {
    let bitmap = Bitmap {
        size: [4, 2],
        pixels: [0, 0, 255, 255].repeat(2),
    };
    let mut frame = Frame {
        atlas: Some(Atlas {
            crisp: bitmap.clone(),
            smooth: bitmap,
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
    let target = Offscreen::new(gpu, SIZE);
    renderer.draw(target.view(), SIZE);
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
    first.post.tint = Some(Tint {
        clip: Rect {
            min: [0.0, 0.0],
            max: [2.0, 4.0],
        },
        color: [1.0, 1.0, 1.0, 0.5],
    });
    let tinted = picture(&gpu, std::slice::from_ref(&first));
    assert_eq!(at(&tinted, 0, 0), [255, 188, 188, 255]);
    assert_eq!(at(&tinted, 0, 3), WHITE);
    assert_eq!(at(&tinted, 2, 0), GREEN);

    // The UI console over the tint: the same cells there are drawn as they are.
    first.ui = console();
    let ui = picture(&gpu, &[first]);
    assert_eq!(at(&ui, 0, 0), RED);
    assert_eq!(at(&ui, 2, 0), GREEN);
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

/// A lost device loses the renderer with it: another one, given a whole frame (what the client
/// sends after `InputEvent::SurfaceLost`), draws the same picture.
#[test]
fn a_new_renderer_draws_a_whole_frame_as_the_old_one_did() {
    let Some(gpu) = gpu() else { return };
    let whole = frame();
    let before = picture(&gpu, std::slice::from_ref(&whole));
    drop(gpu);
    let Some(gpu) = self::gpu() else { return };
    assert!(!gpu.lost());
    assert_eq!(picture(&gpu, &[whole]), before);
}
