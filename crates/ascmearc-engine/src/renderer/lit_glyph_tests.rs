//! Free glyphs lit by the map's light in the vertex shader (`free_glyph.wgsl::lit_colours`,
//! #2544 slice 1) on a real device: a glyph of solid ink filling a cell of four pixels, over a
//! black map of four cells whose light the tests set cell by cell.

use super::tests::{LightGrid, LightSources, TestLight};
use super::tests::{frame, linear};
use super::*;
use crate::frontend::{
    Atlas, Bitmap, Cells, GLYPH_BREATH, GLYPH_CRISP, GLYPH_GLOW, GLYPH_LIGHT, GLYPH_LIT,
    GlyphInstance, GlyphLook, PointLight,
};

const SIZE: [u32; 2] = [16, 4];
const BLACK: [u8; 4] = [0, 0, 0, 255];
/// Flags of a lit open cell, its gain byte 128 (a gain of 1).
const OPEN: [u8; 4] = [1, 128, 0, 0];
const UNLIT: [u8; 4] = [0, 128, 0, 0];

/// The light grid (the margin included: six texels by three): every texel unlit but the four
/// console cells' row, cell `i` lit at `levels[i]` (grey, saturation 1) where it is `Some`.
fn grid(levels: [Option<f32>; 4]) -> LightGrid {
    let mut light = Vec::new();
    let mut flags = Vec::new();
    for y in 0..3 {
        for x in 0..6 {
            let level = (y == 1 && (1..5).contains(&x))
                .then(|| levels[x - 1])
                .flatten();
            let l = level.unwrap_or(0.0);
            light.extend([l, l, l, 1.0].map(f32::to_ne_bytes).concat());
            flags.extend(if level.is_some() { OPEN } else { UNLIT });
        }
    }
    LightGrid {
        size: [6, 3],
        light,
        flags,
    }
}

/// The black map in light `light`, with `glyph` over it, nothing darkening the view.
fn scene(light: TestLight, glyph: GlyphInstance) -> Frame {
    let mut frame = frame();
    // Slot 1 ink all over, slot 0 none.
    let ink = Bitmap {
        size: [8, 4],
        pixels: [0, 0, 0, 0, 255, 255, 255, 255].repeat(4),
    };
    frame.atlas = Some(Atlas {
        crisp: ink.clone(),
        smooth: ink.clone(),
        sdf: ink,
    });
    let p = &mut frame.map.params;
    p.cell_size = [4.0; 2];
    p.grid_size = [4, 1];
    p.clip_max = [16.0, 4.0];
    frame.map.cells = Some(Cells {
        size: [4, 1],
        glyphs: vec![0; 16],
        fg: BLACK.repeat(4),
        bg: BLACK.repeat(4),
        anims: vec![0; 16],
        surface: vec![0; 16],
    });
    light.put(&mut frame);
    let g = &mut frame.glyphs.params;
    g.clip_max = [16.0, 4.0];
    g.cell_size = [4.0; 2];
    g.sdf_cell = [4.0; 2];
    g.sdf_scale = 1.0;
    g.grid_cell = [4.0; 2];
    g.ink = [0.0, 4.0];
    g.keep = 1.0;
    frame.glyphs.instances = Some(vec![glyph]);
    frame.glyphs.split = u32::MAX;
    frame
}

/// A white glyph in the second cell with flags `flags`, taking the light at `light` (its point
/// and its home, map console cells), floor and gain `shade`.
fn white(flags: u32, light: [f32; 4], shade: [f32; 2]) -> GlyphInstance {
    GlyphInstance {
        min: [4.0, 0.0],
        max: [8.0, 4.0],
        turn: [1.0, 0.0],
        color: [1.0; 4],
        glyph: [1, GLYPH_CRISP | flags, 0, 0],
        light,
        shade,
        ..GlyphInstance::default()
    }
}

/// The linear red of each of the glyph's four rows (its second column).
fn rows(gpu: &Gpu, frame: &Frame) -> [f32; 4] {
    let mut renderer = Renderer::new(gpu, OFFSCREEN_FORMAT);
    renderer.take(&mut frame.clone());
    let target = Offscreen::new(gpu, SIZE);
    renderer.draw(target.view(), SIZE);
    let pixels = target.read(gpu).unwrap();
    let pixels = pixels.as_chunks::<4>().0;
    [0, 1, 2, 3].map(|y| linear(pixels[y * 16 + 5][0]))
}

/// Every row of `rows` within an sRGB step or so of `wanted` (linear).
fn assert_near(rows: [f32; 4], wanted: f32) {
    for row in rows {
        assert!((row - wanted).abs() < 0.008, "{rows:?}, wanted {wanted}");
    }
}

/// The exposure of a channel of light `light` under 1 with floor `floor` (`exposure` in
/// `lighting.wgsl`).
fn exposure(light: f32, floor: f32) -> f32 {
    floor + (1.0 - floor) * light
}

const IN_SECOND: [f32; 4] = [1.5, 0.5, 1.5, 0.5];

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_lit_glyph_takes_the_light_at_its_point() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let light = TestLight::Grid(grid([Some(0.1), Some(0.5), Some(0.9), Some(0.3)]));
    let lit = rows(&gpu, &scene(light, white(GLYPH_LIT, IN_SECOND, [0.2, 0.0])));
    assert_near(lit, exposure(0.5, 0.2));
}

/// A glyph sliding in from a cell out of sight takes its home's light; nowhere lit, it is its
/// colour darkened as the view is.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn where_its_point_is_not_lit_a_glyph_takes_its_home_light() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let light = || TestLight::Grid(grid([None, Some(0.5), None, Some(0.25)]));
    let from_dark = white(GLYPH_LIT, [0.5, 0.5, 3.5, 0.5], [0.2, 0.0]);
    assert_near(rows(&gpu, &scene(light(), from_dark)), exposure(0.25, 0.2));
    let mut dark = scene(light(), white(GLYPH_LIT, [0.5, 0.5, 2.5, 0.5], [0.2, 0.0]));
    dark.glyphs.params.keep = 0.5;
    assert_near(rows(&gpu, &dark), 0.5);
}

/// While the view is darkened the floor is too; a glyph that is light itself is only darkened,
/// whatever the light under it.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn the_darkening_scales_the_floor_and_a_light_alone() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let light = || TestLight::Grid(grid([Some(0.0); 4]));
    let mut floor = scene(light(), white(GLYPH_LIT, IN_SECOND, [0.4, 0.0]));
    floor.glyphs.params.keep = 0.5;
    assert_near(rows(&gpu, &floor), exposure(0.0, 0.2));
    let mut burning = scene(light(), white(GLYPH_LIGHT, IN_SECOND, [0.4, 0.0]));
    burning.glyphs.params.keep = 0.25;
    assert_near(rows(&gpu, &burning), 0.25);
}

/// A glowing glyph is kept at most 1 before its gain: a colour of 2 with a gain of a half is a
/// half, not the 1 it would be clamped to by the target.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_glow_keeps_the_colour_in_range_before_its_gain() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let light = TestLight::Grid(grid([Some(0.5); 4]));
    let mut glyph = white(GLYPH_GLOW, IN_SECOND, [0.0, 0.5]);
    glyph.color = [2.0, 2.0, 2.0, 1.0];
    assert_near(rows(&gpu, &scene(light, glyph)), 0.5);
}

/// Every band of a banded glyph takes the glyph's light.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn the_bands_take_the_glyph_s_light() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let light = TestLight::Grid(grid([Some(0.5); 4]));
    let mut glyph = white(GLYPH_LIT, IN_SECOND, [0.2, 0.0]);
    glyph.glyph[2] = 2;
    glyph.bands[0] = [1.0; 3];
    assert_near(rows(&gpu, &scene(light, glyph)), exposure(0.5, 0.2));
}

/// In dynamic light a glyph takes the point sources too: a light at its cell's centre that
/// reaches the cell, the grid's light none, lights it as the light's colour.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn in_dynamic_light_a_glyph_takes_the_point_sources() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let base = grid([Some(0.0); 4]);
    // Light 0 reaches every texel, its share 1 (128) in each channel.
    let reach = [1u32.to_ne_bytes(), [128; 4]].concat().repeat(18);
    let sources = LightSources {
        grid: base.clone(),
        reach,
        lights: vec![PointLight {
            at: [2.5, 1.5],
            reach2: 100.0,
            soft: false,
            rgb: [0.5; 3],
            ..PointLight::default()
        }],
    };
    let glyph = || white(GLYPH_LIT, IN_SECOND, [0.2, 0.0]);
    assert_near(
        rows(&gpu, &scene(TestLight::Grid(base), glyph())),
        exposure(0.0, 0.2),
    );
    assert_near(
        rows(&gpu, &scene(TestLight::Sources(sources), glyph())),
        exposure(0.5, 0.2),
    );
}

/// A glyph's look (#2587) is made of unlit colours and lit after it is made: at the far end of
/// its breath, a lit glyph draws as the same glyph in its far colour with no look.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_look_is_lit_as_the_glyph_is() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let light = || TestLight::Grid(grid([Some(0.5); 4]));
    let at = |glyph: GlyphInstance, looks: Vec<GlyphLook>| {
        let mut frame = scene(light(), glyph);
        // Halfway through a breath of `BREATH_PERIOD` (6 s): its far end.
        frame.map.params.time = 3.0;
        frame.glyphs.looks = Some(looks);
        rows(&gpu, &frame)
    };
    let mut breathing = white(GLYPH_LIT | GLYPH_BREATH, IN_SECOND, [0.2, 0.0]);
    breathing.color = [0.2, 0.2, 0.2, 1.0];
    let row = GlyphLook {
        far: [[0.8; 3]; 4],
        ..GlyphLook::default()
    };
    let mut plain = white(GLYPH_LIT, IN_SECOND, [0.2, 0.0]);
    plain.color = [0.8, 0.8, 0.8, 1.0];
    let wanted = at(plain, Vec::new());
    let drawn = at(breathing, vec![row]);
    for (row, wanted) in drawn.into_iter().zip(wanted) {
        assert!((row - wanted).abs() < 0.008, "{drawn:?}, wanted {wanted}");
    }
    // Lit, not as the look has it.
    assert!(drawn[0] < 0.75, "{drawn:?}");
}
