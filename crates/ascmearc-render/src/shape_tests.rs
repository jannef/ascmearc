//! Shape light (`shape.wgsl`) on a real device: a bar of white ink two pixels wide in the
//! second of four wall cells of four pixels, lit flat cell by cell (each wall takes its own
//! light) and brighter to the left, so the light falls on the bar from its left.

use super::tests::{LightGrid, LightSources, TestLight};
use super::tests::{frame, linear};
use super::*;
use ascmearc_engine::{
    Atlas, Bitmap, Burn, BurnField, BurnParams, Cells, GLYPH_CRISP, GLYPH_LIT, GLYPH_SHAPED,
    GlyphInstance, LightCells, LightMode, PointLight, SkyShadow, TILTED_ALPHA,
};

const SIZE: [u32; 2] = [16, 4];
const WHITE: [u8; 4] = [255, 255, 255, 255];
const BLACK: [u8; 4] = [0, 0, 0, 255];
const LEAN: f32 = 0.5;
const TILT: f32 = 0.6;
/// Each column of light texels' level (the margin included): brighter to the bar's left.
const FROM_LEFT: [f32; 6] = [1.0, 1.0, 0.8, 0.4, 0.2, 0.2];

/// Slot 1: ink in its columns 1 and 2; its distance field a byte a column (outside 0.5, inside
/// 0.875). Slot 0 far from any ink.
fn bar(ink: u8, edge: u8) -> Bitmap {
    Bitmap {
        size: [8, 4],
        pixels: [0, 0, 0, 0, edge, ink, ink, edge].repeat(4),
    }
}

/// The light grid: walls, lit, each column of texels (margin included) at its level.
fn grid(levels: [f32; 6]) -> LightGrid {
    let mut light = Vec::new();
    for _ in 0..3 {
        for level in levels {
            light.extend([level, level, level, 1.0].map(f32::to_ne_bytes).concat());
        }
    }
    LightGrid {
        size: [6, 3],
        light,
        flags: [1 | 2, 128, 0, 0].repeat(18),
    }
}

/// The four cells, black on black but for the bar in the second (`inked`), white, an object's
/// (`object`: marked [`TILTED_ALPHA`]) or a surface's; shape light at `tilt`.
fn map(inked: bool, object: bool, tilt: f32) -> Frame {
    let mut frame = frame();
    frame.atlas = Some(Atlas {
        crisp: bar(255, 0),
        smooth: bar(255, 0),
        sdf: bar(223, 128),
        chars: Vec::new(),
    });
    let p = &mut frame.map.params;
    p.cell_size = [4.0; 2];
    p.grid_size = [4, 1];
    p.clip_max = [16.0, 4.0];
    p.shape_lean = LEAN;
    p.shape_tilt = tilt;
    p.shape_face_band = 0.0;
    p.shape_face_fall = 1.0;
    let mut cells = Cells {
        size: [4, 1],
        glyphs: vec![0; 16],
        fg: BLACK.repeat(4),
        bg: BLACK.repeat(4),
        anims: vec![0; 16],
        ground: Vec::new(),
        shiny: Vec::new(),
    };
    if inked {
        cells.glyphs[4] = 1;
        cells.fg[4..8].copy_from_slice(&WHITE);
        if object {
            cells.fg[7] = TILTED_ALPHA;
        }
    }
    frame.map.cells = Some(cells);
    TestLight::Grid(grid(FROM_LEFT)).put(&mut frame);
    let g = &mut frame.glyphs.params;
    g.clip_max = [16.0, 4.0];
    g.cell_size = [4.0; 2];
    g.sdf_cell = [4.0; 2];
    g.sdf_scale = 1.0;
    g.grid_cell = [4.0; 2];
    g.shape_lean = LEAN;
    frame
}

fn drawn(gpu: &Gpu, frame: &Frame) -> Vec<[u8; 4]> {
    let mut renderer = Renderer::new(gpu, OFFSCREEN_FORMAT);
    renderer.take(&mut frame.clone());
    let target = Offscreen::new(gpu, SIZE);
    renderer.draw(target.view(), SIZE);
    let pixels = target.read(gpu).unwrap();
    pixels.as_chunks::<4>().0.to_vec()
}

/// The red of the bar's two columns (pixels 5 and 6 of the second row).
fn bar_red(picture: &[[u8; 4]]) -> [i32; 2] {
    [5, 6].map(|x| i32::from(picture[16 + x][0]))
}

/// The tilt lights an object's half toward the light more and its far half less: the bar's far
/// column darker with it than without, the near one no darker; off, the two are alike.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn the_tilt_lights_the_half_toward_the_light() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let [near, far] = bar_red(&drawn(&gpu, &map(true, true, TILT)));
    let [plain, other] = bar_red(&drawn(&gpu, &map(true, true, 0.0)));
    assert_eq!(plain, other, "off, the light leans nowhere");
    assert!(far < other && near >= plain, "{near} {plain} {far} {other}");
}

/// A surface's glyph that is no wall (opaque but stopping no light, as the scenes' dark cells
/// are; a floor: not marked) takes no tilt, whatever the light: its tiles would each be lit
/// apart, seams and all.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_surface_takes_no_tilt() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let surface = |tilt| drawn(&gpu, &map(true, false, tilt));
    assert_eq!(surface(TILT), surface(0.0));
}

/// `grid` with the flags of light texel `[x, y]` set to `flags` (`LIT` 1, `OPAQUE` 2, `BLOCKS`
/// 8).
fn with_flags(mut grid: LightGrid, cells: &[([usize; 2], u8)]) -> LightGrid {
    for &([x, y], flags) in cells {
        grid.flags[(y * 6 + x) * 4] = flags;
    }
    grid
}

/// Light texel `[x, y]` of `grid` set to `rgb`.
fn with_light(mut grid: LightGrid, [x, y]: [usize; 2], rgb: [f32; 3]) -> LightGrid {
    let at = (y * 6 + x) * 16;
    let texel = [rgb[0], rgb[1], rgb[2], 1.0].map(f32::to_ne_bytes).concat();
    grid.light[at..at + 16].copy_from_slice(&texel);
    grid
}

const WALL: u8 = 1 | 2 | 8;

/// The bar's cell as a wall (unmarked, lit, opaque, and stopping light; texel `[2, 1]`), its
/// left neighbour `[1, 1]` with flags `left`, drawn in basic light at `tilt`.
fn wall(gpu: &Gpu, left: u8, tilt: f32) -> Vec<[u8; 4]> {
    let mut frame = map(true, false, tilt);
    let grid = with_flags(grid(FROM_LEFT), &[([2, 1], WALL), ([1, 1], left)]);
    TestLight::Grid(grid).put(&mut frame);
    drawn(gpu, &frame)
}

/// In basic light a wall's body is dim: beside walls only (along a wall row, or into the
/// unknown) its ink is drawn as in the dark, darker than its own light draws it, the same on
/// both halves; beside lit open floor, the floor's light falls off from that face, so the ink
/// nearer it is the brighter and both are brighter than the body alone.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_wall_is_lit_on_its_faces_to_open_space_only() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let [shut_left, shut_right] = bar_red(&wall(&gpu, WALL, TILT));
    let [plain, other] = bar_red(&wall(&gpu, WALL, 0.0));
    assert_eq!(shut_left, shut_right, "no open side, no face");
    assert!(shut_left < plain && plain == other, "{shut_left} {plain}");
    let [near, far] = bar_red(&wall(&gpu, 1, TILT));
    assert!(near > far && far > shut_right, "{near} {far} {shut_right}");
    // An open cell out of sight (not lit) is no face.
    assert_eq!(wall(&gpu, 0, TILT), wall(&gpu, WALL, TILT));
}

/// Snow on a wall leaves it a wall: with no open side its body, snow and all, is dim.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn snow_on_a_wall_leaves_its_body_dim() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let snowy = |tilt| {
        let mut frame = map(true, false, tilt);
        frame.map.params.snow_color = [1.0; 3];
        frame.map.cells.as_mut().unwrap().ground =
            [[0; 8], [255, 0, 0, 0, 0, 0, 0, 0], [0; 8], [0; 8]].concat();
        let grid = with_flags(grid(FROM_LEFT), &[([2, 1], WALL), ([1, 1], WALL)]);
        TestLight::Grid(grid).put(&mut frame);
        drawn(&gpu, &frame)[16 + 4][0]
    };
    assert!(snowy(TILT) < snowy(0.0));
}

/// A wall between two open cells lit in different colours shows each one's colour on its own
/// half only: the light on one side does not show through on the other.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_wall_shows_each_side_its_own_light() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let mut frame = map(true, false, TILT);
    let grid = with_flags(grid([0.0; 6]), &[([2, 1], WALL), ([1, 1], 1), ([3, 1], 1)]);
    let grid = with_light(grid, [1, 1], [1.0, 0.0, 0.0]);
    let grid = with_light(grid, [3, 1], [0.0, 0.0, 1.0]);
    TestLight::Grid(grid).put(&mut frame);
    let picture = drawn(&gpu, &frame);
    let [left, right] = [5, 6].map(|x| picture[16 + x]);
    assert!(
        left[0] > left[2] && right[2] > right[0],
        "{left:?} {right:?}"
    );
}

/// A wall is as colourful as the light it takes, in every mode, whatever its own saturation (none
/// under darkvision, as it has no light of its own): each side as its own neighbour's.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_wall_takes_its_neighbours_saturation_with_its_light() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let picture = |mode, tilt| {
        let mut frame = map(true, false, tilt);
        let grid = with_flags(grid([0.0; 6]), &[([2, 1], WALL), ([1, 1], 1), ([3, 1], 1)]);
        let grid = with_light(grid, [1, 1], [1.0, 0.0, 0.0]);
        let grid = with_light(grid, [3, 1], [0.0, 0.0, 1.0]);
        TestLight::Grid(grid).put(&mut frame);
        frame.light_params.mode = mode;
        let flags = &mut frame.light.as_mut().expect("light").flags;
        for x in [2, 3] {
            flags[(6 + x) * 4 + 1] = 0;
        }
        let picture = drawn(&gpu, &frame);
        [5, 6].map(|x| picture[16 + x])
    };
    use LightMode::{Basic, Dynamic, Flat};
    for (mode, tilt) in [(Basic, TILT), (Basic, 0.0), (Dynamic, 0.0), (Flat, 0.0)] {
        let [left, right] = picture(mode, tilt);
        assert!(left[0] > left[2], "{mode:?}, tilt {tilt}: {left:?}");
        if tilt > 0.0 {
            // Green, in neither light, is what the grey one's side shows of it.
            assert!(right[1] > left[1], "{left:?} {right:?}");
        }
    }
}

/// A wall with no lit open cell beside a face it shows keeps its own saturation: under darkvision
/// it is grey, as what is about it is.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_wall_that_takes_no_light_keeps_its_own_saturation() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let mut frame = map(true, false, 0.0);
    frame.map.cells.as_mut().expect("cells").fg[4..7].copy_from_slice(&[255, 0, 0]);
    let grid = with_flags(grid([0.0; 6]), &[([2, 1], WALL)]);
    TestLight::Grid(grid).put(&mut frame);
    frame.light.as_mut().expect("light").flags[(6 + 2) * 4 + 1] = 0;
    let [r, g, b, _] = drawn(&gpu, &frame)[16 + 5];
    assert!(r > 0 && r == g && g == b, "{r} {g} {b}");
}

/// Between two lights alike, both outer halves are brighter and neither darker: each half is lit
/// by its own side.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn between_two_lights_both_halves_are_brighter() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let between = |tilt| {
        let mut frame = map(true, true, tilt);
        TestLight::Grid(grid([1.0, 1.0, 0.5, 1.0, 1.0, 1.0])).put(&mut frame);
        bar_red(&drawn(&gpu, &frame))
    };
    let [left, right] = between(TILT);
    let [plain_left, plain_right] = between(0.0);
    assert_eq!(plain_left, plain_right);
    assert!(
        left > plain_left && right > plain_right,
        "{left} {right} {plain_left}"
    );
}

/// In even light nothing changes, whatever the tilt.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn in_even_light_shape_light_changes_nothing() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let even = |tilt: f32| {
        let mut frame = map(true, true, tilt);
        TestLight::Grid(grid([0.6; 6])).put(&mut frame);
        drawn(&gpu, &frame)
    };
    assert_eq!(even(TILT), even(0.0));
}

/// The sun's light on the cell beside an object tells nothing of the side it is lit from: it
/// comes from the sky, not from that cell. With the bar's cell and those to its right in the
/// terrain's shadow and the cells to its left in the sun, the bar's two halves are lit alike
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_sunlit_cell_beside_an_object_in_shadow_lights_neither_half() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let mut frame = map(true, true, TILT);
    TestLight::Grid(grid([0.2; 6])).put(&mut frame);
    // The sky's light on every cell, hidden (its alpha 1) from the bar's column on.
    let sky = (0..18)
        .flat_map(|i| {
            let hidden = if i % 6 >= 2 { 1.0 } else { 0.0 };
            [0.6, 0.6, 0.6, hidden].map(f32::to_ne_bytes).concat()
        })
        .collect();
    let light = frame.light.as_mut().expect("light");
    light.cells.get_or_insert_with(LightCells::default).sky = Some(sky);
    frame.light_params.sky = SkyShadow {
        step: [0.0, -1.0],
        length: 1.0,
        elevation: 45.0,
        disc: 0.5,
        direct: 1.0,
    };
    let [near, far] = bar_red(&drawn(&gpu, &frame));
    assert!(near.abs_diff(far) <= 1, "near {near}, far {far}");
}

/// Even light on every cell, and one point light that reaches them all, `x` light cells from
/// the grid's left edge on the bar's row: the light the painted highlights face. A quarter of
/// it shows over the even light (`adapted`).
fn lit_from(x: f32) -> TestLight {
    TestLight::Sources(LightSources {
        grid: grid([0.5; 6]),
        reach: [1u32.to_ne_bytes(), [128; 4]].concat().repeat(18),
        lights: vec![PointLight {
            at: [x, 1.5],
            reach2: 100.0,
            rgb: [2.0; 3],
            ..PointLight::default()
        }],
    })
}

/// The bar in its cell, grey, of `shine` and `facets`, with a light at `x` (`lit_from`).
fn shiny(gpu: &Gpu, x: f32, shine: u8, facets: u8) -> Vec<[u8; 4]> {
    drawn(gpu, &shiny_map(x, shine, facets))
}

/// The frame [`shiny`] draws.
fn shiny_map(x: f32, shine: u8, facets: u8) -> Frame {
    let mut frame = map(true, true, 0.0);
    lit_from(x).put(&mut frame);
    frame.map.params.sdf_cell = [4.0; 2];
    frame.map.params.sdf_scale = 1.0;
    let cells = frame.map.cells.as_mut().unwrap();
    cells.fg[4..7].fill(96);
    if shine > 0 {
        cells.shiny = vec![[1, 0, shine.into(), facets.into()]];
    }
    frame
}

/// The painted highlights face the light itself (`sheen_way`), whatever the light around the
/// cell is like: in even light a shiny bar's column toward a light on its left gains, toward
/// one on its right the other; a matte bar is drawn as it is.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_highlight_faces_the_light_where_it_stands() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let [plain_left, plain_right] = bar_red(&shiny(&gpu, 0.5, 0, 1));
    assert_eq!(plain_left, plain_right, "a matte bar is drawn as it is");
    let [left, right] = bar_red(&shiny(&gpu, 0.5, 255, 1));
    assert!(
        left > plain_left && left > right,
        "from the left: {left} {right}"
    );
    let [left, right] = bar_red(&shiny(&gpu, 5.5, 255, 1));
    assert!(
        right > plain_right && right > left,
        "from the right: {left} {right}"
    );
}

/// At noon a lamp's light no longer shows over the day's (`adapted`), and no highlight faces it: a
/// shiny bar in full light beside a bright light is drawn as a matte one.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_highlight_never_faces_a_light_that_no_longer_shows() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let noon = |shine: u8| {
        let mut frame = shiny_map(0.5, shine, 1);
        let cells = frame.light.as_mut().and_then(|l| l.cells.as_mut());
        for texel in cells.expect("cells").base.chunks_mut(16) {
            texel[..12].copy_from_slice(&[1.0f32; 3].map(f32::to_ne_bytes).concat());
        }
        drawn(&gpu, &frame)
    };
    assert_eq!(noon(255), noon(0));
}

/// A thing's facets are its highlight points: down the four pixels of the bar's lit side a
/// smooth bar has one bright stretch, its one point's, and a faceted bar several apart.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn more_facets_take_more_points() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let points = |facets: u8| {
        let picture = shiny(&gpu, 0.5, 255, facets);
        let bright: Vec<bool> = (0..4).map(|y| picture[16 * y + 5][0] > 200).collect();
        (0..4)
            .filter(|&y| bright[y] && (y == 0 || !bright[y - 1]))
            .count()
    };
    assert_eq!(points(1), 1);
    assert!(points(6) > 1);
}

/// Where the map has burnt away (`burn.wgsl`: the death scene), its highlights are gone with
/// it: a shiny bar's cell burnt to blue is drawn as a matte one's.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_burnt_away_cell_takes_no_highlight() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let burnt = |shine: u8| {
        let mut frame = shiny_map(0.5, shine, 6);
        frame.burn = Burn {
            params: BurnParams {
                on: true,
                texel: [16.0, 4.0],
                grain: 1.0,
                ..BurnParams::default()
            },
            field: Some(BurnField::new([1, 1], [([0.0, 0.0, 1.0], 0.0)])),
        };
        drawn(&gpu, &frame)
    };
    let matte = burnt(0);
    assert!(
        matte.iter().all(|p| p[2] > p[0]),
        "burnt to blue: {matte:?}"
    );
    assert_eq!(burnt(255), matte);
}

/// A free glyph's highlights face the light on the screen, however the glyph is turned: the
/// bar turned half round, shiny, gains more on its column toward the light (left).
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_turned_free_glyph_takes_its_highlight_toward_the_light() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let turned = |shine: f32| {
        let mut free = map(false, true, TILT);
        lit_from(0.5).put(&mut free);
        let glyph = GlyphInstance {
            min: [4.0, 0.0],
            max: [8.0, 4.0],
            turn: [-1.0, 0.0],
            color: [0.1, 0.1, 0.1, 1.0],
            glyph: [1, GLYPH_CRISP | GLYPH_SHAPED | GLYPH_LIT, 0, 0],
            tilt: [TILT, std::f32::consts::PI, shine, 1.0],
            light: [1.5, 0.5, 1.5, 0.5],
            ..GlyphInstance::default()
        };
        free.glyphs.instances = Some(vec![glyph]);
        free.glyphs.split = u32::MAX;
        bar_red(&drawn(&gpu, &free))
    };
    let [near, far] = turned(1.0);
    let [plain_near, plain_far] = turned(0.0);
    assert!(
        near - plain_near > far - plain_far,
        "{near} {far} {plain_near} {plain_far}"
    );
}

/// The bar as a free glyph (over empty cells) with its cell's top-left corner `x` pixels from
/// the left, in the colour `color` (linear), shaped at `TILT`.
fn free_bar(gpu: &Gpu, x: f32, color: [f32; 3]) -> Vec<[u8; 4]> {
    let mut free = map(false, true, TILT);
    let glyph = GlyphInstance {
        min: [x, 0.0],
        max: [x + 4.0, 4.0],
        turn: [1.0, 0.0],
        color: [color[0], color[1], color[2], 1.0],
        glyph: [1, GLYPH_CRISP | GLYPH_SHAPED, 0, 0],
        tilt: [TILT, 0.0, 0.0, 0.0],
        ..GlyphInstance::default()
    };
    free.glyphs.instances = Some(vec![glyph]);
    free.glyphs.split = u32::MAX;
    drawn(gpu, &free)
}

/// A glyph is lit by its shape the same as a free glyph (a creature on the move) as in its
/// cell: the bar drawn by the console, and drawn as a free glyph over an empty cell in the
/// colour the console gives it without shape light, the sides read by the free glyph's shader
/// from the same light at its centre, match within a step.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_free_glyph_is_lit_by_its_shape_as_its_cell_would_be() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let in_cell = drawn(&gpu, &map(true, true, TILT));
    let unshaped = drawn(&gpu, &map(true, true, 0.0))[16 + 5];
    let color = [0, 1, 2].map(|c| linear(unshaped[c]));
    let as_free = free_bar(&gpu, 4.0, color);
    for x in 4..8 {
        for y in 0..4 {
            let (a, b) = (in_cell[y * 16 + x], as_free[y * 16 + x]);
            for c in 0..3 {
                let step = (i32::from(a[c]) - i32::from(b[c])).abs();
                assert!(step <= 1, "({x}, {y}): {a:?} {b:?}");
            }
        }
    }
    let [near, far] = bar_red(&as_free);
    assert!(near > far, "{near} {far}");
}

/// Between cells the sides pass smoothly from one cell's to the next: the bar halfway between
/// the second cell and the third is lit halfway between how it is lit in each (the light leans
/// more steeply over the third: 0.8 to 0.4 against 1.0 to 0.8). The gain is linear in the
/// sides here (one side lit), so halfway is the mean, in linear colour.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn between_cells_a_free_glyph_takes_the_sides_weighed() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let grey = [0.5; 3];
    // The bar's two columns, the glyph's cell at `x`, in linear red.
    let columns = |x: f32| {
        let picture = free_bar(&gpu, x, grey);
        let at = x as usize + 1;
        [at, at + 1].map(|x| linear(picture[16 + x][0]))
    };
    let [second, third, between] = [columns(4.0), columns(8.0), columns(6.0)];
    for half in 0..2 {
        let mean = 0.5 * (second[half] + third[half]);
        assert!(
            (between[half] - mean).abs() < 0.01,
            "{second:?} {third:?} {between:?}"
        );
    }
    // The near half brighter, the far half darker, the steeper the lean.
    assert!(second[0] < between[0] && between[0] < third[0]);
    assert!(second[1] > between[1] && between[1] > third[1]);
}
