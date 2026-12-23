use super::*;
use crate::render::free_glyph::FreeGlyph;
use crate::render::title::Mark;

fn scene() -> DeathScene {
    let title = &crate::test_support::GAME.3.title;
    title.death.clone().expect("the death scene")
}

/// The shipped scene with one smooth front, from the death.
fn smooth_front() -> DeathScene {
    DeathScene {
        ragged: 0.0,
        fray: 0.0,
        edge_fires: 0,
        ..scene()
    }
}

const CELL: Vec2 = Vec2::new(10.0, 20.0);
/// The window, a part of a cell over at its right and its bottom.
const WINDOW: Vec2 = Vec2::new(135.0, 230.0);
const SIZE: IVec2 = IVec2::new(14, 12);
/// The cell the player died in.
const DIED: IVec2 = IVec2::new(7, 7);

fn seeded(scene: &DeathScene, seed: u64, died: IVec2) -> Sheet {
    let title = &crate::test_support::GAME.3.title;
    let work = Brushwork {
        easel: Easel::new(&title.canvas, WINDOW, CELL),
        brush: &title.brush,
    };
    Sheet::new(scene, seed, (died.as_vec2() + 0.5) * CELL, died, work)
}

fn sheet(scene: &DeathScene) -> Sheet {
    seeded(scene, 7, DIED)
}

fn catches(sheet: &Sheet, c: IVec2) -> f32 {
    sheet.catches[sheet.index(c).expect("on the sheet")]
}

/// The sheet's free glyphs at `t`, no brighter than `most`.
fn marks(sheet: &Sheet, scene: &DeathScene, t: f32, most: f32) -> Vec<FreeGlyph> {
    let mut out = Vec::new();
    sheet.marks(scene, (t, false), most, (CELL, CELL), &mut out);
    out
}

fn flame(sheet: &Sheet, scene: &DeathScene, d: &Dab, t: f32) -> Option<Mark> {
    sheet.fire(scene, d, t, false)
}

#[test]
fn the_sheet_covers_the_window() {
    let sheet = sheet(&scene());
    assert_eq!((sheet.span, sheet.size), (WINDOW / CELL, SIZE));
    assert_eq!(sheet.field().count(), (SIZE.x * SIZE.y) as usize);
}

#[test]
fn the_fire_spreads_from_where_the_player_died() {
    let scene = smooth_front();
    let sheet = sheet(&scene);
    let at = |c| catches(&sheet, c);
    let first = sheet.catches.iter().fold(f32::MAX, |a, &b| a.min(b));
    assert_eq!(at(DIED), first);
    assert!((first - scene.burn).abs() < 1e-4);
    let (near, far) = (DIED + IVec2::new(2, 0), DIED + IVec2::new(5, 0));
    assert!(at(DIED) < at(near) && at(near) < at(far));
    assert!(at(far) < at(IVec2::ZERO));
}

#[test]
fn a_death_off_the_window_burns_from_its_middle() {
    let sheet = seeded(&smooth_front(), 7, IVec2::new(-3, 40));
    let first = sheet.catches.iter().fold(f32::MAX, |a, &b| a.min(b));
    let middle = (sheet.span / 2.0).as_ivec2();
    assert_eq!(catches(&sheet, middle), first);
}

#[test]
fn the_same_sheet_every_time() {
    let scene = scene();
    let (a, b) = (sheet(&scene), sheet(&scene));
    assert!(a.field().eq(b.field()));
}

#[test]
fn it_burns_at_papers_speed() {
    let scene = smooth_front();
    let sheet = sheet(&scene);
    // The window is `sheet_width` cm across: the front runs `spread` cm a second.
    let cm = 5.0 * scene.sheet_width / sheet.span.x;
    let late = catches(&sheet, DIED + IVec2::new(5, 0)) - catches(&sheet, DIED);
    assert!((late - cm / scene.spread).abs() < 1e-3, "{late}");
    let p = sheet.picture(&scene, 0.0, CELL);
    assert!((p.flame - scene.flame_band / scene.spread).abs() < 1e-6);
    assert!((p.scorch - scene.scorch / scene.spread).abs() < 1e-6);
    assert!((p.cooling - scene.char_band / scene.spread).abs() < 1e-6);
}

/// The charring multiplies the paper's colour: from the bare parchment, darker and darker, to
/// the last of `scorched`.
#[test]
fn the_paper_chars_through_the_scorched_colours() {
    let scene = scene();
    let tints = (sheet(&scene).picture(&scene, 0.0, CELL).tints).map(Vec3::from);
    assert_eq!(tints[0], Vec3::ONE);
    assert!(
        tints.windows(2).all(|w| w[1].cmplt(w[0]).all()),
        "{tints:?}"
    );
    let last = lin(*scene.scorched.last().expect("scorched"));
    let end = tints[PICTURE_TINTS - 1] * lin(scene.parchment);
    assert!((end - last).length() < 1e-5);
}

#[test]
fn a_second_fire_is_lit_on_the_edge() {
    let scene = DeathScene {
        edge_fires: scene().edge_fires,
        ..smooth_front()
    };
    assert!(scene.edge_fires > 0);
    let (sheet, single) = (sheet(&scene), sheet(&smooth_front()));
    // Some cell of the edge catches sooner than the death's front alone would reach it,
    // `edge_fire` seconds after the first.
    let first = scene.burn + scene.edge_fire;
    let lit = (sheet.catches.iter().zip(&single.catches))
        .any(|(&both, &alone)| both < alone - 1e-3 && (both - first).abs() < 1e-3);
    assert!(lit);
}

#[test]
fn a_long_burn_is_sped_up_to_end_in_time() {
    let scene = DeathScene {
        spread: 0.1,
        ..scene()
    };
    let sheet = sheet(&scene);
    assert!(sheet.burnt(&scene) <= scene.burn + scene.burn_most + 1e-3);
}

/// The last pixel, put off as late as the noise can, has crumbled away by the scene's end.
#[test]
fn every_pixel_is_gone_at_the_end() {
    let scene = scene();
    let sheet = sheet(&scene);
    let p = sheet.picture(&scene, 0.0, CELL);
    let gone = p.flame + p.cooling + p.ash + p.fray;
    let end = sheet.burnt(&scene);
    assert!(sheet.catches.iter().all(|at| at + gone <= end + 1e-4));
}

#[test]
fn a_cells_dabs_catch_at_their_own_moments() {
    let scene = scene();
    let sheet = sheet(&scene);
    assert!(sheet.dabs.len() > 3 * sheet.paper.len());
    assert!(sheet.dabs.iter().all(|d| d.catches >= scene.burn));
    assert!(sheet.dabs.is_sorted_by_key(|d| d.catches));
    let split = (0..sheet.paper.len()).any(|i| {
        let mine = sheet.dabs.iter().filter(|d| d.cell == i);
        let (lo, hi) = mine.fold((f32::MAX, f32::MIN), |(lo, hi), d| {
            (lo.min(d.catches), hi.max(d.catches))
        });
        hi - lo > sheet.burning
    });
    assert!(split, "a cell whose dabs are not all on the flames at once");
}

/// The middle of the burn.
fn midway(sheet: &Sheet, scene: &DeathScene) -> f32 {
    (sheet.catches.iter().fold(0.0, |a: f32, &b| a.max(b)) + scene.burn) / 2.0
}

#[test]
fn the_fire_is_drawn_in_glyphs_smaller_than_a_cell() {
    let scene = scene();
    let sheet = sheet(&scene);
    let mid = midway(&sheet, &scene);
    let fire = marks(&sheet, &scene, mid, f32::MAX);
    let flames: Vec<_> = (fire.iter())
        .filter(|g| scene.flame_glyphs.contains(g.ch) && g.color.red > 1.0)
        .collect();
    assert!(!flames.is_empty(), "flames that bloom");
    assert!(flames.iter().all(|g| g.scale < 1.0));
    assert!(fire.iter().any(|g| scene.char_glyphs.contains(g.ch)));
    // Without bloom nothing is brighter than white.
    let dim = marks(&sheet, &scene, mid, 1.0);
    assert!(dim.iter().all(|g| g.color.red <= 1.0));
}

#[test]
fn a_flame_changes_only_with_flicker_on() {
    let scene = scene();
    let sheet = sheet(&scene);
    let mid = midway(&sheet, &scene);
    let d = (sheet.dabs.iter())
        .find(|d| (0.0..sheet.burning / 4.0).contains(&(mid - d.catches)))
        .expect("a dab just caught");
    let shape = |t: f32, flicker| sheet.fire(&scene, d, t, flicker).map(|g| (g.ch, g.turn));
    let later = mid + sheet.burning / 2.0;
    assert_eq!(shape(mid, false), shape(later, false));
    let mut beats = (0..8).map(|k| shape(mid + k as f32 / scene.flicker / 4.0, true));
    let first = beats.next();
    assert!(beats.any(|f| Some(f) != first));
}

#[test]
fn one_flame_to_a_dab_lays_no_dab_of_flames_only() {
    let one = DeathScene {
        flame_dabs: 1.0,
        ..scene()
    };
    assert!(!sheet(&one).dabs.iter().any(|d| d.flame_only));
}

/// The more flames' dabs show while they burn, in the flames' glyphs, and never else.
#[test]
fn a_dab_of_flames_only_is_shown_only_while_it_burns() {
    let scene = scene();
    let sheet = sheet(&scene);
    let more: Vec<_> = sheet.dabs.iter().filter(|d| d.flame_only).collect();
    assert!(!more.is_empty());
    for d in more {
        assert!(d.grain.is_none());
        for k in -8..16 {
            let t = d.catches + k as f32 * sheet.burning / 4.0;
            let shown = flame(&sheet, &scene, d, t);
            let flaming = (0.0..sheet.burning).contains(&(t - d.catches));
            assert_eq!(shown.is_some(), flaming, "{t}: {shown:?}");
            assert!(shown.is_none_or(|g| scene.flame_glyphs.contains(g.ch)));
        }
    }
}

#[test]
fn the_paper_has_its_grain_once_turned() {
    let scene = scene();
    let sheet = sheet(&scene);
    let [from, to] = scene.paper;
    assert_eq!(marks(&sheet, &scene, from, 1.0), []);
    let grain = marks(&sheet, &scene, to.min(scene.burn - sheet.scorching), 1.0);
    let of = |glyphs: &str| grain.iter().filter(|g| glyphs.contains(g.ch)).count();
    assert!(of(&scene.fibre_glyphs) > 0 && of(&scene.crease_glyphs) > 0);
    assert!(grain.iter().all(|g| g.color.alpha < 1.0));
    assert_eq!(of(&scene.char_glyphs), 0, "no fire yet");
}

/// The scene stops at `burnt`: a dab still on the fire then would stay on the night for good.
#[test]
fn nothing_of_the_fire_is_left_at_the_last_moment() {
    let scene = scene();
    for seed in 0..200 {
        for died in [DIED, IVec2::ZERO, IVec2::new(13, 9), IVec2::new(11, 0)] {
            let sheet = seeded(&scene, seed, died);
            let left = marks(&sheet, &scene, sheet.burnt(&scene), 1.0);
            assert!(left.is_empty(), "seed {seed} at {died}: {left:?}");
        }
    }
}
