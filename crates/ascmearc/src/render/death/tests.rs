use super::*;
use crate::render::Rect;
use crate::render::color::LinearRgba;

fn scene() -> DeathScene {
    let content = ascmearc_assets::content().expect("the content");
    let title = content.title().expect("the title scene");
    title.death.clone().expect("the death scene")
}

const CELL: Vec2 = Vec2::new(10.0, 20.0);
/// The title's grid: its cell (0, 0) one cell up and left of the window's corner, and a
/// window of 12 by 10 cells (the title's grid one more on every side).
const ORIGIN: Vec2 = Vec2::new(-10.0, -20.0);
const EXTENT: IVec2 = IVec2::new(14, 12);
/// The viewport's first cell on the title's grid (and so on the sheet).
const VIEW: IVec2 = IVec2::new(1, 3);
/// Where the player died, a level position: the map's cell (6, 4), the title's (7, 7).
const SPOT: IVec2 = IVec2::new(11, 7);

/// A map of 12 by 7 cells under a viewport two rows down the window, a wall in its
/// corner, a creature on it, and nothing drawn in its last row.
fn grid() -> (MapGrid, Vec<FreeGlyph>) {
    let mut grid = MapGrid {
        cell: CELL,
        origin: Vec2::new(0.0, 40.0),
        level_origin: IVec2::new(5, 3),
        clip: Rect::from_corners(Vec2::new(0.0, 40.0), Vec2::new(120.0, 180.0)),
        ..MapGrid::default()
    };
    grid.console.resize(13, 8);
    let floor = Cell {
        ch: '.',
        fg: Rgb::new(0x80, 0x80, 0x80),
        bg: Rgb::new(0x10, 0x10, 0x10),
    };
    grid.console.fill(0, 0, 13, 6, floor);
    let wall = Cell {
        ch: '#',
        fg: Rgb::new(0xc0, 0x80, 0x40),
        bg: Rgb::new(0x30, 0x20, 0x10),
    };
    grid.console.put(0, 0, wall);
    let rat = FreeGlyph::upright(Vec2::new(30.0, 60.0), 'r', LinearRgba::rgb(0.6, 0.3, 0.2));
    (grid, vec![rat])
}

fn sheet(scene: &DeathScene) -> Sheet {
    let (grid, glyphs) = grid();
    let light = VisualLight::default();
    let on = (ORIGIN, EXTENT);
    let content = ascmearc_assets::content().expect("the content");
    let title = content.title().expect("the title scene");
    // The window: the title's grid less a cell on every side.
    let window = (EXTENT - 2).as_vec2() * CELL;
    let work = Brushwork {
        easel: Easel::new(&title.canvas, window, CELL),
        brush: &title.brush,
    };
    Sheet::take(scene, 7, &grid, &light, &glyphs, on, SPOT, work).expect("a sheet")
}

fn at(scene: &DeathScene, t: f32) -> Moment {
    Moment::at(scene, t, false)
}

fn paper(look: Look) -> (Cell, u8, CellLight) {
    match look {
        Look::Paper(cell, glow, light) => (cell, glow, light),
        Look::Burnt(..) => panic!("burnt, not paper"),
        Look::Night(a) => panic!("night {a}, not paper"),
    }
}

/// The sheet's free glyphs at `m`, bloom allowed.
fn marks(sheet: &Sheet, scene: &DeathScene, m: Moment) -> Vec<FreeGlyph> {
    let mut out = Vec::new();
    sheet.marks(scene, m, f32::MAX, &mut out);
    out
}

#[test]
fn the_sheet_is_the_whole_title_grid_with_the_viewport_on_its_cells() {
    let scene = scene();
    let sheet = sheet(&scene);
    assert_eq!((sheet.at, sheet.size), (IVec2::ZERO, EXTENT));
    // The creature, on the map's cell (3, 1), stays where it was on the screen.
    let [rat] = sheet.glyphs.as_slice() else {
        panic!("one glyph: {:?}", sheet.glyphs);
    };
    assert_eq!(rat.pos, Vec2::new(30.0, 60.0));
    // Before anything happens, each cell is as the map drew it, fully lit (a cell the run
    // did not light keeps the colour it was drawn in).
    let (wall, glow, light) = paper(sheet.look(&scene, VIEW, at(&scene, 0.0)));
    assert_eq!(wall.ch, '#');
    assert_eq!(wall.fg, Rgb::new(0xc0, 0x80, 0x40));
    assert_eq!(wall.bg, Rgb::new(0x30, 0x20, 0x10));
    assert_eq!((glow, light.rgb, light.saturation), (0, Vec3::ONE, 1.0));
    // Off the viewport (where the message line was) the sheet is blank, so dark at first.
    let (blank, _, _) = paper(sheet.look(&scene, IVec2::new(5, 1), at(&scene, 0.0)));
    assert_eq!(blank, Cell::BLANK);
    // Off the sheet (the light's margin, outside the window) the night shows, as much of it
    // as has come up.
    let (early, late) = (at(&scene, 0.0), at(&scene, scene.night[1]));
    assert_eq!(sheet.look(&scene, -IVec2::ONE, early), Look::Night(0.0));
    assert_eq!(sheet.look(&scene, -IVec2::ONE, late), Look::Night(1.0));
}

#[test]
fn no_cell_of_the_window_shows_the_night_before_the_burn() {
    let scene = scene();
    let sheet = sheet(&scene);
    let first = sheet.catches.iter().fold(f32::MAX, |a, &b| a.min(b));
    assert!(first >= scene.burn - 1e-4);
    let mut t = 0.0;
    while t < first {
        let m = at(&scene, t);
        for y in 0..EXTENT.y {
            for x in 0..EXTENT.x {
                let g = IVec2::new(x, y);
                let look = sheet.look(&scene, g, m);
                assert!(matches!(look, Look::Paper(..)), "{g} at {t}: {look:?}");
            }
        }
        t += 0.25;
    }
    // Once turned, the rows the message line and the status bar had are bare parchment.
    let turned = at(&scene, scene.paper[1].min(first - 1e-3));
    for g in [IVec2::new(5, 1), IVec2::new(5, 11)] {
        let (cell, _, _) = paper(sheet.look(&scene, g, turned));
        assert_eq!((cell.ch, cell.bg), (' ', scene.parchment), "{g}");
    }
}

#[test]
fn the_runs_light_keeps_its_floor() {
    let lit = Some(CellLight {
        rgb: Vec3::new(0.0, 0.5, 2.0),
        saturation: 0.8,
        gain: 1.0,
    });
    let l = floored(lit);
    assert!((l.rgb.x - TERRAIN_FLOOR).abs() < 1e-6, "{l:?}");
    assert!((l.rgb.y - exposure(0.5, TERRAIN_FLOOR)).abs() < 1e-6);
    assert_eq!((l.rgb.z, l.saturation), (2.0, 0.8));
    assert_eq!(floored(None).rgb, Vec3::ONE);
}

#[test]
fn the_colour_drains_then_the_map_is_ink_on_parchment() {
    let scene = scene();
    let sheet = sheet(&scene);
    let drained = at(&scene, scene.drain[1].min(scene.paper[0]));
    let (_, _, light) = paper(sheet.look(&scene, VIEW, drained));
    assert!(light.saturation < 0.1, "{light:?}");
    // Turned well before the fire comes near.
    let scene = DeathScene {
        paper: [1.0, 2.0],
        ..scene
    };
    let sheet = self::sheet(&scene);
    // Once turned, the never seen last row is bare parchment, and the wall is in ink.
    let turned = at(&scene, scene.paper[1]);
    let (blank, _, light) = paper(sheet.look(&scene, VIEW + IVec2::new(5, 6), turned));
    assert_eq!((blank.ch, blank.bg), (' ', scene.parchment));
    assert!((light.saturation - 1.0).abs() < 1e-6);
    let (wall, _, _) = paper(sheet.look(&scene, VIEW, turned));
    assert!(luma(lin(wall.fg)) < luma(lin(wall.bg)), "{wall:?}");
}

#[test]
fn the_fire_spreads_from_where_the_player_died_and_leaves_the_night() {
    let scene = DeathScene {
        ragged: 0.0,
        fray: 0.0,
        edge_fires: 0,
        ..scene()
    };
    let sheet = sheet(&scene);
    let catches = |c: IVec2| sheet.catches[(c.y * sheet.size.x + c.x) as usize];
    // It starts at the death and grows outwards: nearer cells first, the corners last.
    let death = IVec2::new(7, 7);
    let first = sheet.catches.iter().fold(f32::MAX, |a, &b| a.min(b));
    assert_eq!(catches(death), first);
    assert!((first - scene.burn).abs() < 1e-4);
    let (near, far) = (death + IVec2::new(2, 0), death + IVec2::new(5, 0));
    assert!(catches(death) < catches(near) && catches(near) < catches(far));
    let corner = IVec2::ZERO;
    assert!(catches(far) < catches(corner));
    assert!(sheet.burnt(&scene) <= scene.burn + scene.burn_most + 1e-3);
    // Burning: burnt paper under the flames' dabs, lit by them; then char; then ash the night
    // comes up through; then a hole. Burnt paper is the night's white cell under a dark
    // light, so the light eases from it straight into the night's.
    let char = lin(scene.char);
    let burnt = |look: Look| match look {
        Look::Burnt(light, gone) => (light, gone),
        other => panic!("{other:?}, not burnt"),
    };
    let burning = at(&scene, catches(corner) + 0.01);
    let (light, gone) = burnt(sheet.look(&scene, sheet.at, burning));
    assert!(light.rgb.x > char.x * 1.5 && gone == 0.0, "{light:?}");
    let wash = CellLight {
        rgb: Vec3::new(0.1, 0.1, 0.3),
        saturation: 1.0,
        gain: 1.0,
    };
    let charred = at(
        &scene,
        catches(corner) + sheet.burning + sheet.charring / 2.0,
    );
    let look = sheet.look(&scene, sheet.at, charred);
    assert_eq!(burnt(look).1, 0.0);
    assert!(look.light(wash).rgb.max_element() < 0.1);
    let ash = |k: f32| {
        let t = catches(corner) + sheet.burning + sheet.charring + scene.ash * k;
        sheet.look(&scene, sheet.at, at(&scene, t))
    };
    let (early, late) = (ash(0.2).night(), ash(0.8).night());
    assert!(0.0 < early && early < late && late < 1.0, "{early} {late}");
    let lit = ash(0.8).light(wash).rgb;
    assert!(
        (lit - wash.rgb).length() < (char - wash.rgb).length() * 0.5,
        "{lit}"
    );
    let gone = at(&scene, catches(corner) + sheet.gone(&scene) + 1e-3);
    assert_eq!(sheet.look(&scene, sheet.at, gone), Look::Night(1.0));
    // The creature goes as its cell catches.
    let rat = catches(VIEW + IVec2::new(3, 1));
    assert_eq!(sheet.glyphs(&scene, at(&scene, rat)).count(), 0);
    let before = at(&scene, rat - sheet.scorching - 0.01);
    assert_eq!(sheet.glyphs(&scene, before).count(), 1);
    // At the end everything is night.
    let end = at(&scene, sheet.burnt(&scene) + 1e-3);
    for y in 0..sheet.size.y {
        for x in 0..sheet.size.x {
            let g = sheet.at + IVec2::new(x, y);
            assert_eq!(sheet.look(&scene, g, end), Look::Night(1.0), "{g}");
        }
    }
}

#[test]
fn the_same_sheet_every_time() {
    let scene = scene();
    let (a, b) = (sheet(&scene), sheet(&scene));
    assert_eq!(a.catches, b.catches);
    assert_eq!(a.paper, b.paper);
    let m = at(&scene, 12.3);
    let g = a.at + IVec2::new(4, 2);
    assert_eq!(a.look(&scene, g, m), b.look(&scene, g, m));
}

#[test]
fn it_burns_at_papers_speed_and_chars_ahead_of_the_flames() {
    let scene = DeathScene {
        ragged: 0.0,
        fray: 0.0,
        edge_fires: 0,
        ..scene()
    };
    let sheet = sheet(&scene);
    // The window is `sheet_width` cm across its 14 cells: the front runs `spread` cm a
    // second, so a cell 5 cells along the row from the death catches 5 / 14 of the width
    // over `spread` later.
    let catches = |c: IVec2| sheet.catches[(c.y * sheet.size.x + c.x) as usize];
    let death = IVec2::new(7, 7);
    let cm = 5.0 * scene.sheet_width / EXTENT.x as f32;
    let late = catches(death + IVec2::new(5, 0)) - catches(death);
    assert!((late - cm / scene.spread).abs() < 1e-3, "{late}");
    assert!((sheet.burning - scene.flame_band / scene.spread).abs() < 1e-6);
    assert!((sheet.scorching - scene.scorch / scene.spread).abs() < 1e-6);
    assert!((sheet.fraying - scene.fray / scene.spread).abs() < 1e-6);
    // Charring, as the burn mask draws it over the paper: from the bare parchment, darker
    // and darker to scorched black at the front, where the fire's light reaches it.
    let fire = sheet.stages(&scene);
    assert_eq!(fire.tints.len(), scene.scorched.len() + 1);
    assert_eq!(fire.tints[0], Vec3::ONE);
    assert!(
        fire.tints.windows(2).all(|w| luma(w[1]) < luma(w[0])),
        "{fire:?}"
    );
    let last = lin(*scene.scorched.last().expect("scorched"));
    let parchment = lin(scene.parchment);
    assert!((fire.tints[scene.scorched.len()] * parchment - last).length() < 1e-5);
    assert_eq!(fire.heat, lin(scene.heat) * WARM);
    assert_eq!((fire.scorch, fire.flame), (sheet.scorching, sheet.burning));
    // The cell itself stays the paper, unscorched (the mask chars it pixel by pixel), until
    // its latest neighbour has caught: the front reaches its pixels between their middles.
    let c = death + IVec2::new(5, 0);
    let light = |t: f32| paper(sheet.look(&scene, c, at(&scene, t))).2.rgb;
    let early = light(catches(c) - sheet.scorching - 0.01);
    assert_eq!(light(catches(c) - 0.01), early);
    let latest = (-1..=1)
        .flat_map(|y| (-1..=1).map(move |x| catches(c + IVec2::new(x, y))))
        .fold(f32::MIN, f32::max);
    assert!(latest > catches(c));
    assert_eq!(light(latest - 0.01), early);
    // (Here a cell is 3 cm across, so by then the cell itself may be gone.)
    let burnt = sheet.look(&scene, c, at(&scene, latest + 0.01));
    assert!(!matches!(burnt, Look::Paper(..)), "{burnt:?}");
}

#[test]
fn a_second_fire_is_lit_on_the_edge() {
    let scene = DeathScene {
        ragged: 0.0,
        fray: 0.0,
        ..scene()
    };
    assert!(scene.edge_fires > 0);
    let sheet = sheet(&scene);
    let single = self::sheet(&DeathScene {
        edge_fires: 0,
        ..scene.clone()
    });
    // Some cell of the edge catches sooner than the death's front alone would reach it,
    // `edge_fire` seconds after the first.
    let first = scene.burn + scene.edge_fire;
    let lit = (sheet.catches.iter().zip(&single.catches))
        .any(|(&both, &alone)| both < alone - 1e-3 && (both - first).abs() < 1e-3);
    assert!(lit);
    assert!(sheet.burnt(&scene) <= single.burnt(&scene));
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

#[test]
fn the_fire_is_drawn_in_dabs_finer_than_the_cells() {
    let scene = scene();
    let sheet = sheet(&scene);
    // Several dabs to a cell, each catching at its own moment, and none before the burn.
    assert!(
        sheet.dabs.len() > 3 * sheet.cells.len(),
        "{}",
        sheet.dabs.len()
    );
    assert!(sheet.dabs.iter().all(|d| d.catches >= scene.burn));
    assert!(sheet.dabs.windows(2).all(|w| w[0].catches <= w[1].catches));
    let split = (0..sheet.cells.len()).any(|i| {
        let mine = sheet.dabs.iter().filter(|d| d.cell == i);
        let (lo, hi) = mine.fold((f32::MAX, f32::MIN), |(lo, hi), d| {
            (lo.min(d.catches), hi.max(d.catches))
        });
        hi - lo > sheet.burning
    });
    assert!(split, "a cell whose dabs are not all on the flames at once");
    // While it burns, flames (blooming), char, and ash are drawn about the front; without bloom
    // nothing is brighter than white.
    let mid = (sheet.catches.iter().fold(0.0, |a: f32, &b| a.max(b)) + scene.burn) / 2.0;
    let m = at(&scene, mid);
    let fire = marks(&sheet, &scene, m);
    let flames: Vec<_> = (fire.iter())
        .filter(|g| scene.flame_glyphs.contains(g.ch))
        .collect();
    assert!(!flames.is_empty());
    assert!(flames.iter().any(|g| g.color.red > 1.0));
    assert!(flames.iter().all(|g| g.scale < 1.0), "smaller than a cell");
    assert!(fire.iter().any(|g| scene.char_glyphs.contains(g.ch)));
    let mut dim = Vec::new();
    sheet.marks(&scene, m, 1.0, &mut dim);
    assert!(dim.iter().all(|g| g.color.red <= 1.0));
    // Without flicker a flame stands still; with it, it changes.
    let d = (sheet.dabs.iter())
        .find(|d| (0.0..sheet.burning / 4.0).contains(&(mid - d.catches)))
        .expect("a dab just caught");
    let flame = |m: Moment| sheet.fire(&scene, d, m, f32::MAX).map(|g| (g.ch, g.turn));
    let later = mid + sheet.burning / 2.0;
    assert_eq!(flame(m), flame(at(&scene, later)));
    let flickering = |t: f32| flame(Moment::at(&scene, t, true));
    let beats = (0..8).map(|k| flickering(mid + k as f32 / scene.flicker / 4.0));
    let first = flickering(mid);
    assert!(beats.into_iter().any(|f| f != first));
}

/// `flame_dabs` of the flames' dabs to a dab of the paper (#2606): the more ones are flames
/// only, never scorching, char, ash, or grain; with 1 there are none.
fn flame_only(scene: &DeathScene) -> Vec<Dab> {
    let sheet = sheet(scene);
    sheet.dabs.into_iter().filter(|d| d.flame_only).collect()
}

#[test]
fn more_flames_than_one_lay_dabs_of_flames_only() {
    assert!(scene().flame_dabs > 1.0);
    assert!(!flame_only(&scene()).is_empty());
}

#[test]
fn one_flame_lays_no_dab_of_flames_only() {
    let one = DeathScene {
        flame_dabs: 1.0,
        ..scene()
    };
    assert!(flame_only(&one).is_empty());
}

#[test]
fn a_dab_of_flames_only_has_no_grain() {
    assert!(flame_only(&scene()).iter().all(|d| d.grain.is_none()));
}

/// Shown while it burns and never else, in the flames' glyphs.
#[test]
fn a_dab_of_flames_only_is_shown_only_while_it_burns() {
    let scene = scene();
    let sheet = sheet(&scene);
    for d in sheet.dabs.iter().filter(|d| d.flame_only).take(200) {
        for k in -8..16 {
            let t = d.catches + k as f32 * sheet.burning / 4.0;
            let shown = sheet.fire(&scene, d, at(&scene, t), f32::MAX);
            let flaming = (0.0..sheet.burning).contains(&(t - d.catches));
            assert_eq!(shown.is_some(), flaming, "{t}: {shown:?}");
        }
    }
}

#[test]
fn a_dab_of_flames_only_burns_in_the_flames_glyphs() {
    let scene = scene();
    let sheet = sheet(&scene);
    for d in sheet.dabs.iter().filter(|d| d.flame_only).take(200) {
        let shown = sheet.fire(&scene, d, at(&scene, d.catches), f32::MAX);
        let g = shown.expect("burning");
        assert!(scene.flame_glyphs.contains(g.ch), "{g:?}");
    }
}

#[test]
fn the_paper_has_its_grain_once_turned() {
    let scene = scene();
    let sheet = sheet(&scene);
    // Before the turn only the creature is drawn over the map.
    let before = marks(&sheet, &scene, at(&scene, 0.0));
    assert_eq!(before.len(), 1, "{before:?}");
    // On the paper, before the fire: the ink bled about the map's glyphs, fibres, foxing, and
    // the creases of the folds, all faint, and nothing of the fire.
    let paper = DeathScene {
        paper: [1.0, 2.0],
        ..scene.clone()
    };
    let sheet = self::sheet(&paper);
    let grain = marks(&sheet, &paper, at(&paper, 3.0));
    let bled = grain.iter().filter(|g| g.ch == '#' || g.ch == '.').count();
    assert!(bled > 0);
    let fibres = (grain.iter())
        .filter(|g| paper.fibre_glyphs.contains(g.ch))
        .count();
    assert!(fibres > 0);
    assert!(grain.iter().all(|g| g.color.alpha < 1.0 || g.ch == 'r'));
    let creases = (grain.iter())
        .filter(|g| paper.crease_glyphs.ends_with(g.ch))
        .count();
    assert!(paper.creases == 0 || creases > 0);
    let char = |g: &&FreeGlyph| scene.char_glyphs.contains(g.ch) && g.scale < 1.0;
    assert!(!grain.iter().any(|g| char(&g)), "no fire yet");
}

#[test]
fn nothing_of_the_fire_is_left_at_the_last_moment() {
    // The scene stops at `burnt`: a dab still on the fire then (one beyond the last cell's
    // middle, or frayed later) would stay on the night for good.
    let scene = scene();
    let content = ascmearc_assets::content().expect("the content");
    let title = content.title().expect("the title scene");
    let work = Brushwork {
        easel: Easel::new(&title.canvas, (EXTENT - 2).as_vec2() * CELL, CELL),
        brush: &title.brush,
    };
    let (grid, glyphs) = grid();
    let light = VisualLight::default();
    for seed in 0..200 {
        for spot in [SPOT, IVec2::new(5, 3), IVec2::new(16, 9), IVec2::new(16, 3)] {
            let on = (ORIGIN, EXTENT);
            let sheet =
                Sheet::take(&scene, seed, &grid, &light, &glyphs, on, spot, work).expect("a sheet");
            let end = at(&scene, sheet.burnt(&scene));
            let left = marks(&sheet, &scene, end);
            assert!(left.is_empty(), "seed {seed} at {spot}: {left:?}");
        }
    }
}

/// The burn mask's field (#2400, #2421): each cell's moment it catches. A pixel's ash starts
/// to crumble once its char has cooled, when `Look::Burnt`'s night starts to come up, and
/// crumbles within `ash` seconds; the front's noise puts it off by at most `fraying` either
/// way; so the last pixel has crumbled by the scene's end.
#[test]
fn the_ash_crumbles_within_its_seconds_and_is_gone_at_the_end() {
    let scene = scene();
    let sheet = sheet(&scene);
    let field = sheet.catches();
    assert_eq!(field, &sheet.catches[..]);
    let end = sheet.burnt(&scene);
    let fire = sheet.stages(&scene);
    assert_eq!((fire.cooling, fire.ash), (sheet.charring, scene.ash));
    for &catches in field {
        let crumbles = catches + fire.flame + fire.cooling;
        assert!(crumbles + fire.ash + fire.fray <= end + 1e-4);
    }
    // The death's cell: no night through it just before its ash, all of it once the ash has
    // passed.
    let death = IVec2::new(7, 7);
    let i = ((death - sheet.at).y * sheet.size.x + (death - sheet.at).x) as usize;
    let crumbles = field[i] + sheet.burning + sheet.charring;
    let before = sheet.look(&scene, death, at(&scene, crumbles - 1e-3));
    assert_eq!(before.night(), 0.0, "{before:?}");
    // (Once it has caught all over: here a cell is 3 cm across.)
    let after = (crumbles + scene.ash).max(sheet.holds[i]);
    assert_eq!(sheet.look(&scene, death, at(&scene, after)).night(), 1.0);
    // Its pieces: `pieces` cm of a sheet `sheet_width` cm over its cells' width.
    let piece = scene.pieces * sheet.size.x as f32 / scene.sheet_width * CELL.x;
    assert!((sheet.piece(&scene) - piece).abs() < 1e-4);
}
