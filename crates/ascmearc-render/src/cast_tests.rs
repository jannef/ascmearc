//! The shadows the glyphs cast (`sky_shadow.wgsl`) on a real device: shaped by the
//! caster's ink, not by its cell.

use super::test_gpu::shared;
use super::tests::{LightGrid, TestLight, drawn as draw, frame, fresh};
use super::{OFFSCREEN_FORMAT, Renderer};
use ascmearc_engine::{
    Atlas, Bitmap, CAST_DROP, CAST_JOIN, Cells, CloudShadows, CreatureShadows, Frame, HIDDEN,
    LightCells, LightMode, PointLight, SkyShadow, Solid,
};
use std::f32::consts::FRAC_1_SQRT_2;

/// Cells of 10 × 10 pixels, three columns by four rows.
const CELL: u32 = 10;
const COLS: u32 = 3;
const ROWS: u32 = 4;
/// The caster's cell, the bottom row's middle.
const BOTTOM: [u32; 2] = [1, ROWS - 1];

/// A slot of `CELL` pixels inked where `ink(x, y)`.
fn slot(ink: impl Fn(u32, u32) -> bool) -> Vec<u8> {
    (0..CELL * CELL)
        .map(|i| if ink(i % CELL, i / CELL) { 255 } else { 0 })
        .collect()
}

/// The distance field of a slot inked where `ink` is (`Atlas::sdf`'s encoding): the edge at
/// `SDF_EDGE`, falling by 255 a slot width out from it (`SDF_RANGE` 1), rising as far in.
fn field(ink: &[u8]) -> Vec<u8> {
    let inked = |i: usize| ink[i] > 127;
    let at = |i: usize| ((i as u32 % CELL) as f32, (i as u32 / CELL) as f32);
    (0..ink.len())
        .map(|i| {
            let (x, y) = at(i);
            // To the nearest pixel on the edge's other side, less half a pixel.
            let across = (0..ink.len())
                .filter(|&j| inked(j) != inked(i))
                .map(|j| {
                    let (u, v) = at(j);
                    ((u - x).powi(2) + (v - y).powi(2)).sqrt() - 0.5
                })
                .fold(CELL as f32, f32::min);
            let signed = if inked(i) { -across } else { across };
            let per_pixel = 255.0 / CELL as f32;
            (0.75 * 255.0 - signed * per_pixel).clamp(0.0, 255.0) as u8
        })
        .collect()
}

/// An atlas of three slots side by side: the blank one, `glyph`, and `other` (the glyph
/// [`receiver_at`] puts down).
fn bitmap(glyph: &[u8], other: &[u8]) -> Bitmap {
    let blank = vec![0; glyph.len()];
    let pixels = (0..CELL as usize)
        .flat_map(|y| {
            let row = y * CELL as usize..(y + 1) * CELL as usize;
            [&blank[row.clone()], &glyph[row.clone()], &other[row]].concat()
        })
        .collect();
    Bitmap {
        size: [3 * CELL, CELL],
        pixels,
    }
}

/// The map drawn white under a grey light, the glyph `ink` at cell `caster`,
/// casting `casts` (`Solid::casts`), and the sun's light on every cell, its shadow `shadow`
/// cells a cell of height: the red of each pixel, row-major.
fn drawn(ink: &[u8], cast: ([u32; 2], u8), shadow: [f32; 2]) -> Option<Vec<u8>> {
    drawn_with(ink, cast, shadow, |_| {})
}

/// [`drawn`], with `more` done to the frame before it is drawn.
fn drawn_with(
    ink: &[u8],
    cast: ([u32; 2], u8),
    shadow: [f32; 2],
    more: impl FnOnce(&mut Frame),
) -> Option<Vec<u8>> {
    let gpu = shared()?;
    let mut frame = casting(ink, cast, shadow);
    more(&mut frame);
    let picture = fresh(&gpu, &frame, [COLS * CELL, ROWS * CELL]);
    Some(picture.iter().map(|p| p[0]).collect())
}

/// The frame [`drawn`] draws.
fn casting(ink: &[u8], (caster, casts): ([u32; 2], u8), shadow: [f32; 2]) -> Frame {
    let mut frame = frame();
    let atlas = bitmap(ink, &its_box());
    frame.atlas = Some(Atlas {
        crisp: atlas.clone(),
        sdf: bitmap(&field(ink), &field(&its_box())),
        smooth: atlas,
        chars: Vec::new(),
    });
    let n = (COLS * ROWS) as usize;
    let caster_index = caster[1] * COLS + caster[0];
    frame.map.params.cell_size = [CELL as f32; 2];
    frame.map.params.grid_size = [COLS, ROWS];
    frame.map.params.clip_max = [(COLS * CELL) as f32, (ROWS * CELL) as f32];
    frame.map.params.atlas_columns = 3;
    frame.map.params.sdf_cell = [CELL as f32; 2];
    frame.map.params.drop = 0.5;
    frame.map.cells = Some(Cells {
        size: [COLS, ROWS],
        glyphs: (0..n as u32)
            .flat_map(|i| [u8::from(i == caster_index), 0, 0, 0])
            .collect(),
        // Ink the colour of the ground: only the shadows show.
        fg: [255; 4].repeat(n),
        bg: [255; 4].repeat(n),
        anims: vec![0; 4 * n],
        shiny: Vec::new(),
        ground: Vec::new(),
    });
    let size = [COLS + 2, ROWS + 2];
    let texels = (size[0] * size[1]) as usize;
    TestLight::Grid(LightGrid {
        size,
        light: [0.2, 0.2, 0.2, 1.0f32]
            .map(f32::to_ne_bytes)
            .concat()
            .repeat(texels),
        flags: [1, 128, 0, 0].repeat(texels),
    })
    .put(&mut frame);
    if let Some(light) = frame.light.as_mut() {
        let cells = light.cells.get_or_insert_with(LightCells::default);
        cells.sky = Some(
            [0.8, 0.8, 0.8, 0.0f32]
                .map(f32::to_ne_bytes)
                .concat()
                .repeat(texels),
        );
    }
    let major = shadow[0].abs().max(shadow[1].abs()).max(1e-6);
    frame.light_params.sky = SkyShadow {
        step: shadow.map(|v| v / major),
        length: major,
        elevation: 45.0,
        disc: 0.5,
        direct: 1.0,
    };
    let m = 2;
    let solid = [COLS + 2 * m, ROWS + 2 * m];
    let at = |x: u32, y: u32| (y + m) * solid[0] + x + m;
    let home = at(caster[0], caster[1]);
    // The glyphs' shadows are on with `LightParams::shadows`.
    frame.light_params.shadows = Some(CreatureShadows::default());
    frame.solid = Some(Solid {
        size: solid,
        before: [m; 2],
        cells: vec![0; (solid[0] * solid[1]) as usize],
        casts: (0..solid[0] * solid[1])
            .map(|i| if i == home { casts } else { 0 })
            .collect(),
        ..Solid::default()
    });
    frame
}

/// The red at pixel `x`, `y` of a picture `drawn` made.
fn red(picture: &[u8], x: u32, y: u32) -> u8 {
    picture[(y * COLS * CELL + x) as usize]
}

/// A bar down the left of its cell; and a `U`, two posts and a foot, in the box of its ink.
fn bar() -> Vec<u8> {
    slot(|x, y| (1..4).contains(&x) && y < 8)
}

fn letter_u() -> Vec<u8> {
    slot(|x, y| y < 8 && ((1..3).contains(&x) || (7..9).contains(&x) || y >= 6))
}

fn its_box() -> Vec<u8> {
    slot(|x, y| (1..9).contains(&x) && y < 8)
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_glyph_casts_its_inks_shape_away_from_the_sun_not_its_cells() {
    // The sun in the south: the bar's shadow runs north, two cells long, down the left of the
    // cells above it only.
    let Some(picture) = drawn(&bar(), (BOTTOM, 4), [0.0, -2.0]) else {
        return;
    };
    // The middle of the cell north of it: under the bar's shadow, and beside it.
    let (shaded, lit) = (red(&picture, 12, 25), red(&picture, 17, 25));
    assert!(shaded + 40 < lit, "shaded {shaded}, beside {lit}");
    // Beside the shadow the light is as far from any caster.
    assert!(lit.abs_diff(red(&picture, 5, 25)) <= 2, "{lit}");
    // Hidden under another glyph it still stands there, and casts the same shadow.
    let hidden = drawn_with(&bar(), (BOTTOM, 4), [0.0, -2.0], |frame| {
        let cells = frame.map.cells.as_mut().expect("cells");
        cells.anims[(4 * (BOTTOM[1] * COLS + BOTTOM[0]) + 3) as usize] = HIDDEN;
    });
    assert_eq!(red(&hidden.expect("a device"), 12, 25), shaded);
}

/// Under clouds the light comes from the wide sky, not from the sun's disc alone, and a shadow's
/// edge softens: a cell from the bar, its shadow shades less just inside its edge and
/// more just outside it under an overcast sky than under a clear one.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_shadows_edge_widens_under_clouds() {
    let edge = |direct: f32| {
        let more = |frame: &mut Frame| frame.light_params.sky.direct = direct;
        let picture = drawn_with(&bar(), (BOTTOM, 4), [0.0, -2.0], more)?;
        Some([red(&picture, 13, 25), red(&picture, 14, 25)])
    };
    let (Some([clear_in, clear_out]), Some([cloud_in, cloud_out])) = (edge(1.0), edge(0.3)) else {
        return;
    };
    assert!(
        cloud_in > clear_in && cloud_out < clear_out,
        "inside {clear_in} to {cloud_in}, outside {clear_out} to {cloud_out}"
    );
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_hollow_glyph_casts_its_whole_width_past_its_cell() {
    // The sun in the north: the `U`'s footprint swept south shades the cells below it as its
    // box does, however thin its posts.
    let top = [1, 0];
    let Some(u) = drawn(&letter_u(), (top, 4), [0.0, 2.0]) else {
        return;
    };
    let Some(block) = drawn(&its_box(), (top, 4), [0.0, 2.0]) else {
        return;
    };
    for x in [11, 12, 15, 17, 18] {
        let (hollow, whole) = (red(&u, x, 15), red(&block, x, 15));
        assert!(
            hollow.abs_diff(whole) <= 2,
            "at {x}: {hollow} against {whole}"
        );
    }
    // And it is a shadow: beside it the light is brighter.
    assert!(red(&u, 15, 15) + 40 < red(&u, 5, 15));
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_drop_shadow_lies_under_the_glyphs_ink() {
    // No sky's shadow: a drop shadow alone, just below the bar's foot.
    let Some(picture) = drawn(&bar(), (BOTTOM, CAST_DROP), [0.0, -2.0]) else {
        return;
    };
    let (under, beside) = (red(&picture, 12, 38), red(&picture, 17, 38));
    assert!(
        under + 20 < beside,
        "under the bar {under}, beside {beside}"
    );
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_shadow_cast_aslant_has_no_gaps() {
    // The sun in the south-west at 45°: a block's shadow runs up and right from the bottom left
    // cell, over cells it crosses only at their corners. A sample of every cell it lies on finds
    // it, unbroken.
    let block = slot(|_, y| y < 8);
    let Some(picture) = drawn(&block, ([0, ROWS - 1], 4), [1.5, -1.5]) else {
        return;
    };
    let lit = red(&picture, 25, 5);
    let foot = [0.5, ROWS as f32 - 0.2];
    for k in 0..24 {
        for across in [-0.3, -0.15, 0.0, 0.15, 0.3] {
            // Along the shadow to near its tip, off the caster's own cell.
            let along = 0.5 + 1.4 * k as f32 / 23.0;
            let x = foot[0] + (along + across) * FRAC_1_SQRT_2;
            let y = foot[1] - (along - across) * FRAC_1_SQRT_2;
            if x < 1.0 && y >= ROWS as f32 - 1.0 {
                continue;
            }
            let shade = red(&picture, (x * CELL as f32) as u32, (y * CELL as f32) as u32);
            assert!(
                u16::from(shade) + 30 < u16::from(lit),
                "{along:.2} along, {across} across: {shade}, lit {lit}"
            );
        }
    }
}

/// The left column shaded whole by the game (the sky's light hidden on its cells, the margin's
/// too), under a cloud over every cell, or with a free point light between it and the middle
/// column in dynamic light.
fn beside_the_games(frame: &mut Frame, torch: bool) {
    let size = [COLS + 2, ROWS + 2];
    let light = frame.light.as_mut().expect("light");
    let cells = light.cells.as_mut().expect("cells");
    let sky = cells.sky.as_mut().expect("sky");
    for y in 0..size[1] {
        let alpha = ((y * size[0] + 1) * 16 + 12) as usize;
        sky[alpha..alpha + 4].copy_from_slice(&1.0f32.to_ne_bytes());
    }
    let params = &mut frame.light_params;
    if torch {
        // A free light: no cell's reach names it.
        cells.reach = Some(vec![0; (size[0] * size[1] * 16) as usize]);
        params.mode = LightMode::Dynamic;
        params.lights = vec![PointLight {
            at: [2.0, 2.5],
            reach2: 9.0,
            rgb: [0.2; 3],
            fade: 1.0,
            ..PointLight::default()
        }];
    } else {
        params.clouds = Some(CloudShadows {
            size: 4.0,
            depth: 0.6,
            threshold: -1.0,
            edge: 0.01,
            ..CloudShadows::default()
        });
    }
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_glyphs_full_shadow_is_the_games_under_a_cloud_and_by_a_torch() {
    // A box's shadow north over the middle column, two cells long, beside the left column the game
    // shades whole: as deep there under a cloud (which takes some of the sun's light the shadow
    // would take), and a torch's light stays in both.
    for torch in [false, true] {
        let more = |frame: &mut Frame| beside_the_games(frame, torch);
        let Some(picture) = drawn_with(&its_box(), (BOTTOM, 4), [0.0, -2.0], more) else {
            return;
        };
        // The game's cell, read half a pixel off its middle, takes a little of the lit middle
        // column's light.
        let (glyphs, games) = (red(&picture, 15, 15), red(&picture, 5, 15));
        assert!(
            glyphs.abs_diff(games) <= 6,
            "torch {torch}: the glyph's {glyphs}, the game's {games}"
        );
        assert!(
            glyphs + 30 < red(&picture, 25, 15),
            "torch {torch}: a shadow"
        );
    }
}

/// A box (the atlas's third slot) on cell `receiver`, `casts` tall (`Solid::casts`), beside the
/// caster.
fn receiver_at(frame: &mut Frame, receiver: [u32; 2], casts: u8) {
    let cells = frame.map.cells.as_mut().expect("cells");
    cells.glyphs[(4 * (receiver[1] * COLS + receiver[0])) as usize] = 2;
    let solid = frame.solid.as_mut().expect("solid");
    let m = solid.before[0];
    solid.casts[((receiver[1] + m) * solid.size[0] + receiver[0] + m) as usize] = casts;
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_thing_in_a_taller_things_shadow_is_shaded_whole_or_not_at_all() {
    // The sun in the south, a cell of shadow a cell of height: a box 3.5 cells tall casts north
    // over a box 2 tall two rows up, where the shadow's top falls from about 2.3 cells high at the
    // near edge of its ink to 1.6 at the far one. The shorter box's ink is one surface, shaded
    // alike all over, never cut in two where the shadow's top crosses its height.
    let more = |frame: &mut Frame| receiver_at(frame, [1, 1], 8);
    let Some(picture) = drawn_with(&its_box(), (BOTTOM, 14), [0.0, -1.0], more) else {
        return;
    };
    // Its ink's far and near rows.
    let (far, near) = (red(&picture, 15, 11), red(&picture, 15, 17));
    assert!(far.abs_diff(near) <= 4, "far {far}, near {near}");
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_shadows_edge_crossing_a_standing_thing_leaves_its_ink_whole() {
    // The sun in the south: a bar down the left of its cell, 3 cells tall, casts north over a
    // box a cell tall in the row above, its shadow's edge across the box's ink. The box is one
    // surface, shaded alike all over, never split at the shadow's edge.
    let more = |frame: &mut Frame| receiver_at(frame, [1, ROWS - 2], 4);
    let Some(picture) = drawn_with(&bar(), (BOTTOM, 12), [0.0, -1.0], more) else {
        return;
    };
    // The box's ink on the left, in the bar's shadow's lane, and on the right, out of it.
    let (left, right) = (red(&picture, 12, 24), red(&picture, 17, 24));
    assert!(left.abs_diff(right) <= 4, "left {left}, right {right}");
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_shadows_top_is_measured_from_the_casters_ink_not_its_middle() {
    // The sun in the south, 0.8 of a cell of shadow a cell of height: a box 3 cells tall casts
    // north over a box 2 tall in the row above. Measured from the caster's ink's end (its cell's
    // north edge), the shadow's top over the lower box's middle is 3 - 0.5 / 0.8 = 2.4 cells
    // high, above the box: its ink is in the shadow, as the ground about it is. (From the
    // caster's middle it would be 3 - 1 / 0.8 = 1.75, under the box's top, which then stayed
    // lit.)
    let more = |frame: &mut Frame| receiver_at(frame, [1, ROWS - 2], 8);
    let Some(picture) = drawn_with(&its_box(), (BOTTOM, 12), [0.0, -0.8], more) else {
        return;
    };
    // The box's ink, and the ground lit beside it.
    let (ink, lit) = (red(&picture, 15, 24), red(&picture, 5, 24));
    assert!(
        u16::from(ink) + 40 < u16::from(lit),
        "the ink {ink}, lit {lit}"
    );
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_thin_shadow_over_part_of_a_standing_thing_shades_it_by_its_share() {
    // The sun in the south: a bar down the left of its cell, 3 cells tall, casts north over a box a
    // cell tall in the row above, across a third of its width. The box's ink takes that share of
    // the shadow, all of it alike: not none because the bar's lane misses its middle, which would
    // turn it whole from lit to dark as the sun turned.
    let more = |frame: &mut Frame| receiver_at(frame, [1, ROWS - 2], 4);
    let Some(picture) = drawn_with(&bar(), (BOTTOM, 12), [0.0, -1.0], more) else {
        return;
    };
    // The box's ink out of the bar's lane, the ground lit beside it, and the ground in the full
    // shadow in the row above.
    let [ink, lit, full] =
        [(17, 24), (5, 24), (12, 15)].map(|(x, y)| u16::from(red(&picture, x, y)));
    assert!(
        full + 15 < ink && ink + 15 < lit,
        "the ink {ink}, lit {lit}, in full shadow {full}"
    );
}

/// Two boxes, each with the font's margin beside its ink, side by side on the bottom row, casting
/// `casts` (the left one's, the right one's), the sun in the south: the red of row `y` on their
/// cells' shared edge and in the middle of the left one's shadow.
fn side_by_side(casts: [u8; 2], y: u32) -> Option<(u8, u8)> {
    let more = |frame: &mut Frame| receiver_at(frame, [0, ROWS - 1], casts[0]);
    let picture = drawn_with(&its_box(), (BOTTOM, casts[1]), [0.0, -1.0], more)?;
    let edge = red(&picture, 9, y).max(red(&picture, 10, y));
    Some((edge, red(&picture, 5, y)))
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn things_side_by_side_cast_one_shadow_across_the_margin_between_their_inks() {
    // Two plants (boxes) 2 cells tall, their inks a tenth of a cell short of their cells' sides
    // (the font's margin), then two fences: the cell north of them is shaded across their shared
    // edge as in the middle, not lit in a pale seam down the edge.
    for group in [1, 2] {
        let Some((edge, middle)) = side_by_side([8 | (group * CAST_JOIN); 2], 25) else {
            return;
        };
        assert!(
            edge.abs_diff(middle) <= 4,
            "{group}: the edge {edge}, the middle {middle}"
        );
    }
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn things_side_by_side_keep_their_own_shadows_unless_both_join() {
    // A statue beside a bush, two posts, and a fence beside a bush: each shadow keeps its ink's
    // width, the cell north of them lit in a seam down their shared edge.
    for casts in [
        [8 | CAST_JOIN, 8],
        [8, 8],
        [8 | CAST_JOIN, 8 | (2 * CAST_JOIN)],
    ] {
        let Some((edge, middle)) = side_by_side(casts, 25) else {
            return;
        };
        assert!(
            middle + 30 < edge,
            "{casts:?}: the edge {edge}, the middle {middle}"
        );
    }
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn shadows_side_by_side_meet_without_a_seam_where_their_penumbra_is_wide() {
    // Two plants (boxes) 4 cells tall: three cells north of them the penumbra is wide, and their
    // shadows still join across the shared edge, not meet there in two half penumbras.
    let Some((edge, middle)) = side_by_side([16 | CAST_JOIN; 2], 5) else {
        return;
    };
    assert!(
        edge.abs_diff(middle) <= 4,
        "the edge {edge}, the middle {middle}"
    );
}

/// A plant, a club: a crown two tenths of a cell short of each side over a thin trunk, on the
/// bottom row, the sun in the south-south-west, `more` done to the frame: the red of row 22 (2.25
/// cells down) where the left margin's shadow would be (1.38 cells across, the crown's shadow's
/// left edge at 1.58), in the crown's shadow, and lit far from it.
fn beside_a_club(more: impl FnOnce(&mut Frame)) -> Option<[u8; 3]> {
    let club = slot(|x, y| (y < 4 && (2..8).contains(&x)) || (y < 8 && (4..6).contains(&x)));
    let picture = drawn_with(&club, (BOTTOM, 4 | CAST_JOIN), [1.0, -2.0], more)?;
    Some([14, 20, 5].map(|x| red(&picture, x, 22)))
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_thing_alone_casts_its_inks_width_with_the_sun_off_noon() {
    // Its shadow runs up and right from its crown's ink, no wider. The margin beside the crown
    // casts nothing, so no slab as wide as the cell, with a straight edge at the crown's foot, runs
    // off beside it.
    let Some([margin, shaded, lit]) = beside_a_club(|_| {}) else {
        return;
    };
    assert!(
        margin.abs_diff(lit) <= 4,
        "beside the crown's shadow {margin}, lit {lit}"
    );
    assert!(shaded + 30 < lit, "in it {shaded}, lit {lit}");
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_thing_joins_only_the_side_a_neighbour_casts_on() {
    // A plant beside the club on its right: the club's shadow runs on to its cell's side there, and
    // keeps its ink's width on its left, where nothing casts.
    let Some([margin, _, lit]) =
        beside_a_club(|frame| receiver_at(frame, [2, ROWS - 1], 4 | CAST_JOIN))
    else {
        return;
    };
    assert!(
        margin.abs_diff(lit) <= 4,
        "beside the crown's shadow {margin}, lit {lit}"
    );
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn staggered_things_side_by_side_cast_one_shadow() {
    // Two plants (boxes) 2 cells tall, the second a row up and a column left, the sun in the south:
    // their shadows run north side by side and join across the cells' shared edge, as abreast ones
    // do.
    let more = |frame: &mut Frame| receiver_at(frame, [0, ROWS - 2], 8 | CAST_JOIN);
    let Some(picture) = drawn_with(&its_box(), (BOTTOM, 8 | CAST_JOIN), [0.0, -1.0], more) else {
        return;
    };
    let edge = red(&picture, 9, 15).max(red(&picture, 10, 15));
    let middle = red(&picture, 5, 15);
    assert!(
        edge.abs_diff(middle) <= 4,
        "the edge {edge}, the middle {middle}"
    );
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_run_with_the_sun_aslant_casts_a_band_edged_along_the_run() {
    // Two fence posts (small squares) abreast in the second row, the sun in the south-west: their
    // joined shadow starts along the posts' feet, so the ground below their feet between them is
    // lit, not shaded in a tooth running from a post's corner straight across the sun's way.
    let post = slot(|x, y| (3..7).contains(&x) && (3..7).contains(&y));
    let more = |frame: &mut Frame| {
        receiver_at(frame, [0, 1], 8 | CAST_JOIN);
        frame.map.cells.as_mut().expect("cells").glyphs[4 * COLS as usize] = 1;
    };
    let Some(picture) = drawn_with(&post, ([1, 1], 8 | CAST_JOIN), [1.0, -1.0], more) else {
        return;
    };
    let (gap, lit) = (red(&picture, 9, 18), red(&picture, 5, 38));
    assert!(gap.abs_diff(lit) <= 4, "below the gap {gap}, lit {lit}");
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_full_shadow_beside_a_casters_cell_is_even_up_to_its_edge() {
    // A block's shadow north over the middle column, beside a left column of casters (trees: solid,
    // standing, blank glyphs) the game shades whole. A shadow takes its share of the grid's light
    // weighed as the grid's light is, the casters' cells in it too, so a full shadow is as deep at
    // the column's edge as in its middle, not a darker ramp toward the edge.
    let block = slot(|_, y| y < 8);
    let more = |frame: &mut Frame| {
        let size = [COLS + 2, ROWS + 2];
        let light = frame.light.as_mut().expect("light");
        let sky = light
            .cells
            .as_mut()
            .and_then(|c| c.sky.as_mut())
            .expect("sky");
        for y in 0..size[1] {
            let alpha = ((y * size[0] + 1) * 16 + 12) as usize;
            sky[alpha..alpha + 4].copy_from_slice(&1.0f32.to_ne_bytes());
        }
        let solid = frame.solid.as_mut().expect("solid");
        let m = solid.before[0];
        for y in 0..ROWS {
            let i = ((y + m) * solid.size[0] + m) as usize;
            solid.cells[i] = 1;
            solid.casts[i] = 4;
        }
    };
    let Some(picture) = drawn_with(&block, (BOTTOM, 4), [0.0, -2.0], more) else {
        return;
    };
    let (edge, middle) = (red(&picture, 11, 15), red(&picture, 15, 15));
    assert!(
        edge.abs_diff(middle) <= 3,
        "near the casters' edge {edge}, the middle {middle}"
    );
    assert!(middle + 30 < red(&picture, 25, 15), "a shadow");
}

/// The shadows' buffer is drawn again only when something it is made from changed: painted over
/// by hand, it keeps the paint through a frame that changed nothing of it.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn still_shadows_are_drawn_once_and_changed_ones_again() {
    let Some(gpu) = shared() else {
        return;
    };
    let size = [COLS * CELL, ROWS * CELL];
    let paint = vec![7; (4 * size[0] * size[1]) as usize];
    // What the next frame has besides the parameters, from the first one.
    type Next = fn(&mut Frame, Frame);
    let cases: [(&str, [f32; 2], Next, bool); 8] = [
        ("time", [0.0, -2.0], |f, _| f.time = 1.0, false),
        ("atlas", [0.0, -2.0], |f, first| f.atlas = first.atlas, true),
        (
            "cells",
            [0.0, -2.0],
            |f, first| f.map.cells = first.map.cells,
            true,
        ),
        ("solid", [0.0, -2.0], |f, first| f.solid = first.solid, true),
        ("light", [0.0, -2.0], |f, first| f.light = first.light, true),
        (
            "sun",
            [0.0, -2.0],
            |f, _| f.light_params.sky.length = 1.0,
            true,
        ),
        ("depth", [0.0, 0.0], |f, _| f.map.params.drop = 0.2, true),
        // The drop shadows alone read no light.
        (
            "light, no sun",
            [0.0, 0.0],
            |f, first| f.light = first.light,
            false,
        ),
    ];
    for (name, shadow, next, again) in cases {
        let first = casting(&bar(), (BOTTOM, 4 | CAST_DROP), shadow);
        let mut renderer = Renderer::new(&gpu, OFFSCREEN_FORMAT);
        renderer.take(&mut first.clone());
        draw(&gpu, &mut renderer, size);
        let _ = (renderer.sky_shadows.buffer).set(&gpu, size, &paint);
        let mut frame = first.clone();
        (frame.atlas, frame.map.cells) = (None, None);
        (frame.solid, frame.light) = (None, None);
        next(&mut frame, first);
        renderer.take(&mut frame);
        draw(&gpu, &mut renderer, size);
        let drawn = renderer.sky_shadows.buffer.read(&gpu) != paint;
        assert_eq!(drawn, again, "{name}");
        // Another size is another buffer, all zeros until it is drawn.
        draw(&gpu, &mut renderer, [size[0] + CELL, size[1]]);
        let resized = renderer.sky_shadows.buffer.read(&gpu);
        assert!(resized.contains(&255), "{name}, resized");
    }
}

/// The caster `ink` at the bottom, `quarters` of a cell tall, known to stop light and to have a
/// shape, on dark ground under a torch far south of it.
fn by_a_torch(ink: &[u8], quarters: u8) -> Option<Vec<u8>> {
    drawn_with(ink, (BOTTOM, quarters), [0.0; 2], |frame| {
        let light = frame.light.as_mut().expect("light");
        // `BLOCKS` and `FOOTPRINT`.
        light.flags[(4 * ((BOTTOM[1] + 1) * (COLS + 2) + BOTTOM[0] + 1)) as usize] |= 8 | 128;
        torch(frame);
    })
}

/// `frame` without a sun, under a torch far south of the grid.
fn torch(frame: &mut Frame) {
    let light = frame.light.as_mut().expect("light");
    let cells = light.cells.as_mut().expect("cells");
    (cells.sky, cells.reach) = (None, None);
    let params = &mut frame.light_params;
    params.mode = LightMode::Dynamic;
    params.lights = vec![PointLight {
        at: [2.5, 9.0],
        reach2: 200.0,
        rgb: [0.8; 3],
        fade: 1.0,
        ..PointLight::default()
    }];
}

/// A shadow is the same wherever the grid lies: a thing a cell south of it casts its shape onto it,
/// from the sun and from a torch.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_thing_off_the_grid_casts_its_shape_onto_it() {
    let off = |frame: &mut Frame| {
        let solid = frame.solid.as_mut().expect("solid");
        let m = solid.before[0];
        let i = ((ROWS + m) * solid.size[0] + BOTTOM[0] + m) as usize;
        solid.casts[i] = 12;
        solid.creature_glyphs = vec![0; solid.casts.len()];
        solid.creature_glyphs[i] = 1;
        let light = frame.light.as_mut().expect("light");
        light.flags[(4 * ((ROWS + 1) * (COLS + 2) + BOTTOM[0] + 1)) as usize] |= 8 | 128;
    };
    let by_the_sun = drawn_with(&bar(), (BOTTOM, 0), [0.0, -2.0], off);
    let by_a_torch = drawn_with(&bar(), (BOTTOM, 0), [0.0; 2], |frame| {
        off(frame);
        torch(frame);
    });
    for (by, picture) in [("sun", by_the_sun), ("torch", by_a_torch)] {
        let Some(picture) = picture else { return };
        let (shaded, lit) = (red(&picture, 12, 25), red(&picture, 17, 25));
        assert!(
            shaded.saturating_add(30) < lit,
            "{by}: shaded {shaded}, beside {lit}"
        );
    }
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_thing_casts_its_inks_shape_from_a_torch_too() {
    let (Some(bar), Some(low), Some(u), Some(block)) = (
        by_a_torch(&bar(), 12),
        by_a_torch(&bar(), 4),
        by_a_torch(&letter_u(), 12),
        by_a_torch(&its_box(), 12),
    ) else {
        return;
    };
    // The cell north of the bar: under its shadow, and beside it.
    let (shaded, lit) = (red(&bar, 12, 25), red(&bar, 17, 25));
    assert!(shaded + 30 < lit, "shaded {shaded}, beside {lit}");
    // Its own ink takes the light, as does the ground south of it.
    assert!(red(&bar, 12, 34) + 10 > lit && red(&bar, 12, 39) + 10 > lit);
    // A hollow glyph casts its whole width, as from the sun.
    for x in [11, 13, 15, 17, 18] {
        let (hollow, whole) = (red(&u, x, 25), red(&block, x, 25));
        assert!(hollow.abs_diff(whole) <= 2, "at {x}: {hollow}, {whole}");
    }
    // The ground within it, behind its foot, is lit.
    let (within, open) = (red(&u, 14, 33), red(&bar, 14, 33));
    assert!(within.abs_diff(open) <= 2, "within {within}, open {open}");
    // A low thing's shadow lightens along its length.
    let taken = |y| i32::from(red(&low, 17, y)) - i32::from(red(&low, 12, y));
    assert!(taken(25) > taken(5) + 10, "{} to {}", taken(25), taken(5));
}
