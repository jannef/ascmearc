//! Free glyphs lit by the map's light in the vertex shader (`free_glyph.wgsl::lit_colours`) on a
//! real device: a glyph of solid ink filling a cell of four pixels, over a black map of four cells
//! whose light the tests set cell by cell.

use super::tests::{LightGrid, LightSources, TestLight};
use super::tests::{frame, linear};
use super::*;
use ascmearc_engine::{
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
        chars: Vec::new(),
    });
    let p = &mut frame.map.params;
    p.cell_size = [4.0; 2];
    p.sdf_cell = [4.0; 2];
    p.sdf_scale = 1.0;
    p.grid_size = [4, 1];
    p.clip_max = [16.0, 4.0];
    frame.map.cells = Some(Cells {
        size: [4, 1],
        glyphs: vec![0; 16],
        fg: BLACK.repeat(4),
        bg: BLACK.repeat(4),
        anims: vec![0; 16],
        ground: Vec::new(),
        shiny: Vec::new(),
    });
    light.put(&mut frame);
    let g = &mut frame.glyphs.params;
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
    // A home far off the grid, within the light's margin: the light's first cell.
    let mut far = scene(light(), white(GLYPH_LIT, [2.5, 0.5, -3.5, 0.5], [0.2, 0.0]));
    let light = far.light.as_mut().expect("light");
    let base = [0.5f32, 0.5, 0.5, 0.0].map(f32::to_ne_bytes).concat();
    (light.size, light.margin) = ([12, 9], 4);
    light.flags = [vec![1, 255, 0, 0], vec![0; 4 * 107]].concat();
    light.flags.rotate_right(4 * 4 * 12);
    let cells = light.cells.as_mut().expect("cells");
    cells.base = base.repeat(108);
    assert_near(rows(&gpu, &far), exposure(0.5, 0.2));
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
/// reaches the cell, the grid's light none, lights it as the light's colour, and so does a free
/// light (a spell's flash), which no reach names.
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
        rows(&gpu, &scene(TestLight::Sources(sources.clone()), glyph())),
        exposure(0.5, 0.2),
    );
    let unreached = LightSources {
        reach: vec![0; sources.reach.len()],
        ..sources
    };
    let mut free = scene(TestLight::Sources(unreached), glyph());
    free.light_params.reached = 0;
    assert_near(rows(&gpu, &free), exposure(0.5, 0.2));
}

/// A glyph's look is made of unlit colours and lit after it is made: at the far end of its breath,
/// a lit glyph draws as the same glyph in its far colour with no look.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_look_is_lit_as_the_glyph_is() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let light = || TestLight::Grid(grid([Some(0.5); 4]));
    let at = |glyph: GlyphInstance, looks: Vec<GlyphLook>| {
        let mut frame = scene(light(), glyph);
        // Halfway through a breath of `BREATH_PERIOD`: its far end.
        frame.time = 3.0;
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

/// `frame` with thick air (density 1) on every cell, dimming by `e^-1`, glowing whole in
/// white: the solid cells the console and the free glyphs read it from (`solid.rs`).
fn in_air(mut frame: Frame) -> Frame {
    let margin = 2;
    let size = [4 + 2 * margin, 1 + 2 * margin];
    let cells = (size[0] * size[1]) as usize;
    frame.solid = Some(ascmearc_engine::Solid {
        size,
        before: [margin; 2],
        cells: vec![0; cells],
        air: vec![255; cells],
        ..Default::default()
    });
    let air = (1.0, 1.0, [1.0; 3]);
    let m = &mut frame.map.params;
    (m.air_dim, m.air_glow, m.air_color) = air;
    let g = &mut frame.glyphs.params;
    (g.air_dim, g.air_glow, g.air_color) = air;
    frame
}

/// Air dims what lies in it, a free glyph whole as the map's ground beside it, and glows with
/// no light but the point lights': the grid's light (the ambient, the sky) lights none of it.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn air_dims_the_ground_and_a_lit_glyph_and_the_grids_light_lights_none_of_it() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let light = || TestLight::Grid(grid([Some(0.5); 4]));
    let ground = |frame: &mut Frame| {
        if let Some(cells) = frame.map.cells.as_mut() {
            cells.bg[..4].copy_from_slice(&[255; 4]);
        }
    };
    let mut clear = scene(light(), white(GLYPH_LIT, IN_SECOND, [0.2, 0.0]));
    ground(&mut clear);
    let mut hazy = in_air(clear.clone());
    ground(&mut hazy);
    let read = |frame: &Frame| {
        let mut renderer = Renderer::new(&gpu, OFFSCREEN_FORMAT);
        renderer.take(&mut frame.clone());
        let target = Offscreen::new(&gpu, SIZE);
        renderer.draw(target.view(), SIZE);
        let pixels = target.read(&gpu).unwrap();
        let pixels = pixels.as_chunks::<4>().0;
        // The ground of the first cell, and the glyph in the second.
        [linear(pixels[16 + 1][0]), linear(pixels[16 + 5][0])]
    };
    let ([ground, glyph], [ground_air, glyph_air]) = (read(&clear), read(&hazy));
    assert!(ground > 0.2 && glyph > 0.2, "lit: {ground}, {glyph}");
    let kept = (-1.0f32).exp();
    assert!(
        (ground_air - ground * kept).abs() < 0.01,
        "{ground} → {ground_air}"
    );
    assert!(
        (glyph_air - glyph * kept).abs() < 0.01,
        "{glyph} → {glyph_air}"
    );
}

/// The air's glow fades with the distance from the light through it: each light's light reaching
/// the air is kept `e^(−dim · density · d)` at `d` cells from it, so with `air_dim` 1 in air of
/// density 1 the air glows as it does with no fade on the light's own cell, and three cells away as
/// a light `e^-3` as bright would make it.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn the_airs_glow_fades_with_the_distance_from_the_light() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let base = grid([Some(0.0); 4]);
    // Light 0 reaches every texel, its share 1 (128) in each channel.
    let reach = [1u32.to_ne_bytes(), [128; 4]].concat().repeat(18);
    // On the point read in the first cell (a quarter pixel short of its middle, each way).
    let light = PointLight {
        at: [1.375, 1.375],
        reach2: 10_000.0,
        soft: false,
        rgb: [0.5; 3],
        ..PointLight::default()
    };
    let sources = LightSources {
        grid: base,
        reach,
        lights: vec![light],
    };
    let glyph = white(GLYPH_LIT, IN_SECOND, [0.2, 0.0]);
    let read = |dim: f32| {
        let mut frame = in_air(scene(TestLight::Sources(sources.clone()), glyph));
        frame.map.params.air_dim = dim;
        let mut renderer = Renderer::new(&gpu, OFFSCREEN_FORMAT);
        renderer.take(&mut frame);
        let target = Offscreen::new(&gpu, SIZE);
        renderer.draw(target.view(), SIZE);
        let pixels = target.read(&gpu).unwrap();
        let pixels = pixels.as_chunks::<4>().0;
        // The black ground of the first and the fourth cell: the air's glow alone.
        [0, 3].map(|k| linear(pixels[16 + 4 * k + 1][0]))
    };
    // The glow of a light `p` reaching the air (`through_air`: eased by its brightest channel).
    let glow = |p: f32| p / (1.0 + p);
    let falloff = |d: f32| 0.5 * (1.0 - d * d / light.reach2);
    let ([near, far], [near_faded, far_faded]) = (read(0.0), read(1.0));
    assert!((near - glow(falloff(0.0))).abs() < 0.01, "{near}");
    assert!((far - glow(falloff(3.0))).abs() < 0.01, "{far}");
    assert!((near_faded - near).abs() < 0.01, "{near} → {near_faded}");
    let wanted = glow(falloff(3.0) * (-3.0f32).exp());
    assert!(
        (far_faded - wanted).abs() < 0.01,
        "{far_faded}, wanted {wanted}"
    );
}
