//! The map console's burn mask (`burn.wgsl`, `Frame::burn`) on a real device: the console of
//! `tests.rs` (two by two cells of two pixels: red ink top left, a green background top right,
//! black below) burnt away pixel by pixel to blue, each pixel at its own stage.

use super::tests::frame;
use super::*;
use ascmearc_engine::{BURN_LOOKS, Burn, BurnField, BurnLook, BurnParams, MapTexel};

const SIZE: [u32; 2] = [4, 4];
const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const BLACK: [u8; 4] = [0, 0, 0, 255];

/// The picture of the last of `frames`, row by row.
fn picture(gpu: &Gpu, frames: &[Frame]) -> Vec<[u8; 4]> {
    let mut renderer = Renderer::new(gpu, OFFSCREEN_FORMAT);
    for frame in frames {
        renderer.take(&mut frame.clone());
    }
    let target = Offscreen::new(gpu, SIZE);
    renderer.draw(target.view(), SIZE);
    let pixels = target.read(gpu).unwrap();
    pixels.as_chunks::<4>().0.to_vec()
}

/// The console as it is, unburnt, by rows.
const WHOLE: [[u8; 4]; 16] = [
    RED, RED, GREEN, GREEN, RED, RED, GREEN, GREEN, BLACK, BLACK, BLACK, BLACK, BLACK, BLACK,
    BLACK, BLACK,
];

/// A linear value as the target's sRGB byte.
fn srgb(v: f32) -> u8 {
    let s = if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    };
    (s.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// Whether two pictures are the same within one step of each channel.
fn near(a: &[[u8; 4]], b: &[[u8; 4]]) -> bool {
    a.len() == b.len()
        && (a.iter().zip(b)).all(|(p, q)| p.iter().zip(q).all(|(&x, &y)| x.abs_diff(y) <= 1))
}

/// The map mode's look 0: it burns, painted blue, its char light grey to heavy black, its hot
/// colour green; look 1 is soot, half of the way to the light grey.
fn looks() -> [BurnLook; BURN_LOOKS] {
    let mut looks = [BurnLook::default(); BURN_LOOKS];
    looks[0] = BurnLook {
        char_light: [0.5; 3],
        paint: [0.0, 0.0, 1.0],
        hot: [0.0, 1.0, 0.0],
        ..BurnLook::default()
    };
    looks[1] = BurnLook {
        char_light: [0.5; 3],
        soot: 0.5,
        ..BurnLook::default()
    };
    looks
}

/// A cell of the map's fire of `look`, catching at `catch` and burning out at `out`, caught
/// all over `span` after catching and released `span` before burning out.
fn fire(look: u8, catch: f32, out: f32, span: f32) -> MapTexel {
    let (hold, release) = (span, span);
    MapTexel {
        catch,
        out,
        look: Some(look),
        hold,
        release,
        beside: false,
    }
}

/// A cell outside the fire whose moments the cells beside it read.
fn beside(catch: f32, out: f32) -> MapTexel {
    MapTexel {
        catch,
        out,
        beside: true,
        ..MapTexel::default()
    }
}

/// The console's frame with the map's fire over it: a texel a cell (two by two cells of two
/// pixels), `texels` row-major, at `time`; no noise, no scorching, the paint fading in a
/// moment, no heat.
fn on_fire(texels: [MapTexel; 4], time: f32) -> Frame {
    let mut frame = frame();
    frame.burn = Burn {
        params: BurnParams {
            on: true,
            texel: [2.0; 2],
            time,
            grain: 1.0,
            scorch: 0.001,
            settle: 0.001,
            cooling: 1.0,
            looks: looks(),
            ..BurnParams::default()
        },
        field: Some(BurnField::map([2, 2], texels)),
    };
    frame
}

/// A picture's pixel as the target's bytes from linear `rgb`.
fn lin([r, g, b]: [f32; 3]) -> [u8; 4] {
    [srgb(r), srgb(g), srgb(b), 255]
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn outside_the_fire_or_before_its_scorching_the_map_is_drawn_whole() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let none = beside(0.0, 10.0);
    assert_eq!(picture(&gpu, &[on_fire([none; 4], 5.0)]), WHOLE);
    // A cell in the fire long before it catches: its scorching has not begun.
    let early = [fire(0, 9.0, 20.0, 1.0), none, none, none];
    assert_eq!(picture(&gpu, &[on_fire(early, 5.0)]), WHOLE);
}

/// The top-right cell caught at 0; the others are outside the fire, their moments later than
/// its own: by its hold it is painted all over, glyph and all, and the fire stays in it.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_caught_cell_is_painted_and_the_fire_stays_in_its_cell() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let late = beside(10.0, 30.0);
    let caught = [late, fire(0, 0.0, 20.0, 5.0), late, late];
    let picture_ = picture(&gpu, &[on_fire(caught, 4.9)]);
    for (y, row) in picture_.chunks(4).enumerate() {
        let painted = if y < 2 { [BLUE; 2] } else { [BLACK; 2] };
        assert_eq!(row[..2], WHOLE[y * 4..y * 4 + 2], "row {y}");
        assert_eq!(row[2..], painted, "row {y}");
    }
    // Once it holds, the paint thins to its body and the console's cell shows through.
    assert_eq!(picture(&gpu, &[on_fire(caught, 5.1)]), WHOLE);
    let mut body = on_fire(caught, 5.1);
    body.burn.params.body = 0.5;
    let p = picture(&gpu, &[body]);
    let cell = [p[2], p[3], p[6], p[7]];
    assert!(near(&cell, &[lin([0.0, 0.5, 0.5]); 4]), "{p:?}");
}

/// The paint is drawn before the light: a map darkened by half (`dim`, its cells unlit) darkens it
/// too.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn the_paint_is_lit_as_its_cell() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let late = beside(10.0, 30.0);
    let mut frame = on_fire([fire(0, 0.0, 20.0, 5.0), late, late, late], 4.9);
    frame.map.params.dim = 0.5;
    let p = picture(&gpu, &[frame]);
    let cell = [p[0], p[1], p[4], p[5]];
    assert!(near(&cell, &[lin([0.0, 0.0, 0.5]); 4]), "{p:?}");
}

/// Two cells side by side catching at 0 and 4: between their centres the moment runs from 0
/// to 4, so at 0.5 the front has painted half of the left cell, pixel by pixel.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn the_front_moves_through_the_cells_finer_than_a_cell() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let row = |time: f32| {
        let (a, b) = (fire(0, 0.0, 20.0, 9.0), fire(0, 4.0, 24.0, 9.0));
        let picture_ = picture(&gpu, &[on_fire([a, b, a, b], time)]);
        picture_[..4].to_vec()
    };
    assert_eq!(row(0.5), [BLUE, RED, GREEN, GREEN]);
    assert_eq!(row(3.5), [BLUE, BLUE, BLUE, GREEN]);
}

/// Burnt out, the console's cell shows (what the fire left), glowing with `embers` of the hot
/// colour, which fades out over `cooling`; just before, from its release, it is painted again,
/// its flame giving way to the embers.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn burnt_out_the_cell_shows_with_its_embers_cooling() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    // Outside the fire, burning out with it: each pixel's out is the cell's.
    let late = beside(10.0, 10.0);
    let at = |time: f32| {
        let mut frame = on_fire([late, late, late, fire(0, 0.0, 10.0, 2.0)], time);
        frame.burn.params.embers = 0.5;
        picture(&gpu, &[frame])
    };
    let corner = |p: &[[u8; 4]]| [p[10], p[11], p[14], p[15]];
    // Released (at 8), not yet out: painted, its flame (none here) giving way to the embers
    // only in the `settle` before its burn-out.
    assert!(near(&corner(&at(9.0)), &[lin([0.0, 0.0, 1.0]); 4]));
    // Out at 10, half cooled at 10.5: a quarter of the glow over the black cell.
    assert!(near(&corner(&at(10.5)), &[lin([0.0, 0.125, 0.0]); 4]));
    assert_eq!(at(11.0), WHOLE);
}

/// A cell that does not burn scorches to its soot and no further: half of the way to the
/// light char, the glyph kept.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn soot_stops_at_its_share_of_the_char() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let late = beside(10.0, 30.0);
    let sooted = picture(
        &gpu,
        &[on_fire([late, fire(1, 0.0, 0.0, 0.0), late, late], 50.0)],
    );
    let green = lin([0.25, 0.75, 0.25]);
    assert!(near(&sooted[2..4], &[green; 2]), "{sooted:?}");
    assert_eq!(sooted[..2], WHOLE[..2]);
}

/// The flames' dabs burn over a caught cell only: none before it catches, none once it has burnt
/// out, and none of a look without flames.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn the_flames_burn_between_their_cells_moments() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let late = beside(10.0, 30.0);
    // How many pixels eight dabs of an all-ink glyph change at `time`.
    let changed = |time: f32, opacity: f32| {
        let bare = on_fire([late, late, fire(0, 0.0, 20.0, 5.0), late], time);
        let mut aflame = bare.clone();
        let p = &mut aflame.burn.params;
        (p.dabs, p.dab_size, p.dab_count, p.dab_glyphs[0]) = (8.0, 1.0, 1, 1);
        p.looks[0].flames = [[1.0, 1.0, 1.0, opacity]; 4];
        let [bare, aflame] = [bare, aflame].map(|f| picture(&gpu, &[f]));
        bare.iter().zip(&aflame).filter(|(a, b)| a != b).count()
    };
    assert!(changed(4.9, 1.0) > 0);
    for (time, opacity) in [(-0.5, 1.0), (20.5, 1.0), (4.9, 0.0)] {
        assert_eq!(changed(time, opacity), 0, "{time}, {opacity}");
    }
}

/// The fire overhangs a cell beside it by up to `edge` texels, by a noise: none of it without
/// an edge, some of its pixels with one.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn the_fire_overhangs_the_cells_beside_it() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let late = beside(10.0, 30.0);
    // By 9 the right cell's pixels, outside the fire, would have caught (their moments
    // between 0 and 10), and the left cell is not yet caught all over.
    let left = fire(0, 0.0, 40.0, 15.0);
    let caught = [left, late, left, late];
    let right = |edge: f32| {
        let mut frame = on_fire(caught, 9.0);
        frame.burn.params.edge = edge;
        let p = picture(&gpu, &[frame]);
        (0..4)
            .flat_map(|y| [p[y * 4 + 2], p[y * 4 + 3]])
            .collect::<Vec<_>>()
    };
    let whole: Vec<_> = (0..4)
        .flat_map(|y| [WHOLE[y * 4 + 2], WHOLE[y * 4 + 3]])
        .collect();
    assert_eq!(right(0.0), whole);
    let over = right(1.0);
    assert!(over.contains(&BLUE) && over != [BLUE; 8], "{over:?}");
}

/// The overhang runs both ways: a burning cell's own pixels near a cell beside it that does
/// not burn are given to that cell by the same noise, showing it (its background, and its ink
/// as at its pixel nearest them), so the edge wanders either side of the cells' line. None
/// without an edge; some, and only the look of the cells beside, with one.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn the_fire_gives_way_to_the_cells_beside_it() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    // The right column burns, painted all over by 4.9; the left is beside it: the red ink
    // top left, black below.
    let late = beside(10.0, 30.0);
    let caught = fire(0, 0.0, 20.0, 5.0);
    let right = |edge: f32| {
        let mut frame = on_fire([late, caught, late, caught], 4.9);
        frame.burn.params.edge = edge;
        let p = picture(&gpu, &[frame]);
        (0..4)
            .flat_map(|y| [p[y * 4 + 2], p[y * 4 + 3]])
            .collect::<Vec<_>>()
    };
    assert_eq!(right(0.0), [BLUE; 8]);
    let given = right(1.0);
    assert!(given.contains(&RED), "{given:?}");
    assert!(
        given.iter().all(|q| [BLUE, RED, BLACK].contains(q)),
        "{given:?}"
    );
}

/// Two burning cells side by side at different stages meet off the cells' line: the
/// left has caught all over and thinned (to no body here: the console's cell shows), the right
/// is still painted. Without an edge the paint stops exactly on the line; with one, the more
/// painted cell's paint reaches into the other in places, by a noise, and keeps all its own.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn burning_cells_at_different_stages_meet_off_the_cells_line() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let (thinned, painted) = (fire(0, 0.0, 40.0, 1.0), fire(0, 0.0, 40.0, 20.0));
    let at = |edge: f32| {
        let mut frame = on_fire([thinned, painted, thinned, painted], 5.0);
        frame.burn.params.edge = edge;
        picture(&gpu, &[frame])
    };
    let column = |p: &[[u8; 4]], x: usize| (0..4).map(|y| p[y * 4 + x]).collect::<Vec<_>>();
    let plain = at(0.0);
    for x in 0..2 {
        assert_eq!(column(&plain, x), column(&WHOLE, x), "{plain:?}");
        assert_eq!(column(&plain, x + 2), [BLUE; 4], "{plain:?}");
    }
    let edged = at(1.0);
    assert_eq!(column(&edged, 2), [BLUE; 4], "{edged:?}");
    assert_eq!(column(&edged, 3), [BLUE; 4], "{edged:?}");
    // The left cell's pixels by the line: painted in places, never all of them.
    let reached = column(&edged, 1);
    let whole = column(&WHOLE, 1);
    assert!(reached != whole, "{edged:?}");
    assert_eq!(column(&edged, 0), column(&WHOLE, 0), "{edged:?}");
}

/// A thinned burning cell meets a cell outside the fire painted, so its console's cell
/// does not show up to the cells' line: thinned to no body here, nothing of the paint is left
/// without an edge, and some of it by the line with one.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_thinned_cell_meets_the_cells_outside_the_fire_painted() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let late = beside(10.0, 30.0);
    let thinned = fire(0, 0.0, 40.0, 1.0);
    let at = |edge: f32| {
        let mut frame = on_fire([late, thinned, late, thinned], 5.0);
        frame.burn.params.edge = edge;
        picture(&gpu, &[frame])
    };
    assert_eq!(at(0.0), WHOLE);
    let edged = at(1.0);
    assert!(edged.contains(&BLUE), "{edged:?}");
}

/// A burning cell burns out all over at its moment, by soot too: the soot's own moment, later than
/// every fire beside it (here the 100 another fire gave it), is no part of the cell's, so none of
/// its pixels by the soot burn on after the rest.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_cell_by_soot_burns_out_with_itself() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let (burnt, soot) = (fire(0, 0.0, 10.0, 2.0), fire(1, 0.0, 100.0, 0.0));
    let p = picture(&gpu, &[on_fire([burnt, soot, burnt, soot], 12.0)]);
    for y in 0..4 {
        assert_eq!(p[y * 4..y * 4 + 2], WHOLE[y * 4..y * 4 + 2], "{p:?}");
    }
}

/// Grass beside a tree, which burns far longer: the grass's pixels by the tree read its
/// burn-out no more than `apart` later than their own, so they burn out with the grass, not
/// halfway to the tree's, while the tree burns on.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_cell_beside_a_slower_one_burns_out_with_itself() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let (grass, tree) = (fire(0, 0.0, 10.0, 2.0), fire(0, 0.0, 100.0, 2.0));
    let at = |apart: f32| {
        let mut frame = on_fire([grass, tree, grass, tree], 13.0);
        frame.burn.params.apart = apart;
        // Painted all through its burn, so the tree's fire shows.
        frame.burn.params.body = 1.0;
        picture(&gpu, &[frame])
    };
    let grass_side = |p: &[[u8; 4]]| (0..4).all(|y| p[y * 4..y * 4 + 2] == WHOLE[y * 4..y * 4 + 2]);
    let tree_side =
        |p: &[[u8; 4]]| (0..4).all(|y| p[y * 4 + 2..y * 4 + 4] != WHOLE[y * 4 + 2..y * 4 + 4]);
    let near = at(2.0);
    assert!(grass_side(&near) && tree_side(&near), "{near:?}");
    // Read as far apart as they are, the grass by the tree would burn on with it.
    assert!(!grass_side(&at(1000.0)));
}

/// What a burning cell gave to the cell beside it lasts only as long as the cell's own paint:
/// once that has gone, what the fire left shows there as on the rest of the cell, and nothing
/// of the fire is left on either side.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn the_edge_leaves_nothing_once_the_fire_is_out() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let late = beside(10.0, 10.0);
    let mut frame = on_fire([late, late, late, fire(0, 0.0, 10.0, 2.0)], 11.0);
    frame.burn.params.edge = 1.0;
    assert_eq!(picture(&gpu, &[frame]), WHOLE);
}

/// Soot and the cells beside the fire meet as the fire and they do: the soot reaches into them
/// in places and gives way to them in others.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn soot_and_the_cells_beside_it_meet_off_the_cells_line() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let late = beside(10.0, 30.0);
    let soot = fire(1, 0.0, 0.0, 0.0);
    let at = |edge: f32| {
        let mut frame = on_fire([late, soot, late, late], 50.0);
        frame.burn.params.edge = edge;
        picture(&gpu, &[frame])
    };
    let green = lin([0.25, 0.75, 0.25]);
    let sooted = |p: &[[u8; 4]]| {
        (0..16)
            .filter(|&i| p[i] != WHOLE[i])
            .map(|i| (i % 4 >= 2 && i < 8, p[i]))
            .collect::<Vec<_>>()
    };
    // Without an edge exactly its cell is sooted.
    let plain = sooted(&at(0.0));
    assert_eq!(plain.len(), 4);
    assert!(
        plain
            .iter()
            .all(|&(inside, q)| inside && near(&[q], &[green]))
    );
    // With one, some of it lies outside its cell, or some of its cell is left as it was.
    let edged = at(1.0);
    let moved = sooted(&edged);
    assert!(
        moved.len() != 4 || moved.iter().any(|&(inside, _)| !inside),
        "{edged:?}"
    );
}

/// The map's fire skips what cannot change a pixel (the burn-out's warp while no texel
/// about the cell can burn out yet, the overhang's noise while no neighbour is more painted):
/// pictures with the skips are those without them, pixel for pixel, all through a burn. Texels
/// a little over a pixel here, so the pixels lie all over their cells and read their own noise
/// and neighbours: cells burning out early and late, thinned and painted, soot, and the cells
/// beside the fire.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn the_skips_change_no_pixel() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let (a, b) = (fire(0, 0.0, 12.0, 1.0), fire(0, 1.0, 30.0, 6.0));
    let (c, d) = (fire(0, 2.0, 20.0, 2.0), fire(0, 0.5, 45.0, 12.0));
    let (soot, late) = (fire(1, 0.0, 50.0, 0.0), beside(8.0, 50.0));
    let texels = [a, b, c, late, d, a, soot, b, c, d, b, a, late, c, a, d];
    let at = |time: f32, texel: f32| {
        let mut frame = frame();
        frame.burn = Burn {
            params: BurnParams {
                on: true,
                texel: [texel; 2],
                time,
                fray: 4.0,
                grain: 1.5,
                scorch: 2.0,
                settle: 3.0,
                flare: 2.0,
                warmth: 0.5,
                cooling: 6.0,
                embers: 0.3,
                edge: 0.5,
                body: 0.4,
                looks: looks(),
                ..BurnParams::default()
            },
            field: Some(BurnField::map([4, 4], texels)),
        };
        frame
    };
    // One renderer with the skips and one without, each drawing every moment in turn.
    let skipping = Renderer::new(&gpu, OFFSCREEN_FORMAT);
    super::shaders::FULL_BURN.set(true);
    let full = Renderer::new(&gpu, OFFSCREEN_FORMAT);
    super::shaders::FULL_BURN.set(false);
    let mut renderers = [skipping, full];
    let target = Offscreen::new(&gpu, SIZE);
    let mut burnt = 0;
    for texel in [1.25, 1.5] {
        for step in 0..120 {
            let time = -1.0 + 0.5 * step as f32;
            let [with, without] = renderers.each_mut().map(|renderer| {
                renderer.take(&mut at(time, texel));
                renderer.draw(target.view(), SIZE);
                target.read(&gpu).unwrap()
            });
            assert_eq!(with, without, "at {time}, texels of {texel}");
            burnt += usize::from(with.as_chunks::<4>().0 != WHOLE);
        }
    }
    assert!(burnt > 120, "{burnt}");
}
