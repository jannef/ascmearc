//! The fire's field and clock (`fire_burn.rs`) on the courtyard's grass.

use super::*;
use crate::settings::Settings;
use crate::test_support::GAME;
use ascmearc_simulation::World;

/// The courtyard, the game as the client tracks it.
fn courtyard() -> Tracked<Game> {
    let content = crate::test_support::CONTENT.clone();
    let world = World::new(content, "courtyard", None).expect("a run");
    Tracked::new(Game::from_world(world, "fire".into()))
}

fn at(seconds: f32) -> VisualTime {
    VisualTime {
        seconds,
        frozen: false,
    }
}

fn look() -> &'static FireLook {
    &GAME.3.fire
}

fn effects() -> Effects {
    Settings::default().effective_effects(false)
}

/// (14, 5): grass in sight of the player, by itself.
const LIT: Pos = Pos::new(14, 5);

/// The courtyard under a clear sky with the grass at [`LIT`] set alight, the field following
/// each turn at visual times 0, 10, 20, ...: the game, the fire, and the next turn's visual time.
fn alight() -> (Tracked<Game>, Fire, f32) {
    let mut game = courtyard();
    let mut fire = Fire::default();
    game.apply(&"weather:clear".parse().expect("an action"));
    fire.update(&game, look(), &at(0.0), &effects(), &[]);
    game.apply(&"zone:fire@14,5,0".parse().expect("an action"));
    fire.update(&game, look(), &at(10.0), &effects(), &[]);
    (game, fire, 20.0)
}

/// The grass at [`LIT`] as the courtyard shows it before the fire: in its season's phase
/// (`crate::leaves` in core), withered in the courtyard's winter.
fn grass() -> TerrainId {
    match courtyard().world.perception().cell(LIT) {
        ascmearc_simulation::perception::CellView::Visible(t) => t,
        other => panic!("the grass is in sight: {other:?}"),
    }
}

#[test]
fn without_fire_there_is_no_field_and_no_mask() {
    let game = courtyard();
    let mut fire = Fire::default();
    fire.update(&game, look(), &at(0.0), &effects(), &[]);
    let grid = grid_over(&game);
    fire.place(
        &grid,
        (game.world.content(), &GAME.3),
        |_| 0,
        Palette::default(),
        &effects(),
    );
    assert!(fire.cells.is_empty() && fire.shown().is_empty());
    assert_eq!(fire.pack(true, false), Burn::default());
}

/// A map grid of 30 by 12 cells of 10 by 20 pixels over the level's corner.
fn grid_over(_game: &Game) -> MapGrid {
    let mut grid = MapGrid {
        cell: glam::Vec2::new(10.0, 20.0),
        ..MapGrid::default()
    };
    grid.console.resize(30, 12);
    grid
}

/// A cell caught in sight is in the field at the game's moment; its burnable neighbours are
/// its next, caught at the game's catch moment; and until it has caught all over, by the clock, the
/// console draws it as the grass it was.
#[test]
fn a_blaze_in_sight_is_drawn_as_it_was_until_it_holds() {
    let (game, fire, _) = alight();
    let view = game.world.perception();
    let blaze = view.blaze(LIT).expect("burning");
    let e = fire.cells[&LIT];
    assert_eq!(e.catch, blaze.lit.seconds() as f64);
    let burn = game
        .world
        .content()
        .terrain(blaze.from)
        .burn
        .expect("burns");
    assert_eq!(e.out, e.catch + f64::from(burn.burns));
    assert!(e.until_hold > 0.0 && e.hold() <= e.release(), "{e:?}");
    let next = fire.cells[&Pos::new(15, 5)];
    assert_eq!(next.kind, Kind::Next);
    let catch = (game.world.catching())
        .find(|&(p, _)| p == Pos::new(15, 5))
        .map(|(_, at)| at.seconds() as f64);
    assert_eq!(Some(next.catch), catch, "the game's own moment");
    let grass_catch = burn.catch.clear;
    assert_eq!(
        next.catch,
        e.catch + f64::from(grass_catch),
        "clear weather"
    );
    // The turn has only begun to play: the cell is the grass it was.
    assert_eq!(fire.shown(), [(LIT, grass())]);
    // Played (half a second on) it has caught, but not yet all over.
    assert!(fire.d < e.hold());
}

/// The clock plays each turn over `catch_up`, stands between turns, and never runs past the
/// game; a turn far longer than `jump` plays only its last `replay` seconds.
#[test]
fn the_clock_plays_each_turn_a_little_behind() {
    let (mut game, mut fire, now) = alight();
    let look = look();
    let g = |game: &Game| game.world.perception().time().seconds() as f64;
    let before = g(&game);
    game.apply(&"wait".parse().expect("an action"));
    fire.update(&game, look, &at(now), &effects(), &[]);
    assert_eq!(fire.d, before, "the turn starts where the clock stood");
    fire.update(&game, look, &at(now + look.catch_up / 2.0), &effects(), &[]);
    assert!(fire.d > before && fire.d < g(&game));
    fire.update(&game, look, &at(now + look.catch_up * 3.0), &effects(), &[]);
    assert_eq!(fire.d, g(&game), "caught up, and standing");
    // Turns past without the field following (as a long rest's are): far behind, it jumps.
    for _ in 0..8 {
        game.apply(&"wait".parse().expect("an action"));
    }
    fire.update(&game, look, &at(now + 100.0), &effects(), &[]);
    assert_eq!(fire.d, g(&game) - f64::from(look.replay));
}

/// The field's texels on the grid: the burning cell's look and its moments from the game's
/// time, the cells beside it their outside moments, and the rest none; and the mask sent
/// once, again when the host asks.
#[test]
fn the_field_is_laid_on_the_grid_and_sent_when_it_changes() {
    let (game, mut fire, _) = alight();
    let grid = grid_over(&game);
    fire.place(
        &grid,
        (game.world.content(), &GAME.3),
        |_| 0,
        Palette::default(),
        &effects(),
    );
    let burn = fire.pack(true, false);
    let p = burn.params;
    assert!(p.on);
    assert_eq!((p.texel, p.level), ([10.0, 20.0], [0, 0]));
    let grass = fire.cells[&LIT].look;
    let flames = p.looks[usize::from(grass)].flames;
    assert!(flames.iter().all(|c| c[3] == look().flame), "{flames:?}");
    assert_eq!(p.looks[usize::from(SOOT)].flames, [[0.0; 4]; 4]);
    let field = burn.field.expect("the field");
    assert_eq!(field.size, [30, 12]);
    let texel = |x: usize, y: usize| {
        let i = (y * 30 + x) * 16;
        let f = |k: usize| {
            f32::from_ne_bytes(field.texels[i + 4 * k..i + 4 * k + 4].try_into().unwrap())
        };
        [f(0), f(1), f(2), f(3)]
    };
    let e = fire.cells[&LIT];
    let lit = texel(14, 5);
    assert_eq!(lit[0], (e.catch - fire.g) as f32);
    assert_eq!(lit[2], f32::from(e.look) + 1.0);
    assert_eq!(texel(0, 11)[2], 0.0, "far from the fire: none");
    assert_eq!(fire.pack(true, false).field, None);
    assert!(fire.pack(true, true).field.is_some());
    assert_eq!(fire.pack(false, false), Burn::default());
}

/// With `motion` off there is no field: cells change whole at the turn's end.
#[test]
fn without_motion_there_is_no_field() {
    let mut game = courtyard();
    let mut fire = Fire::default();
    let still = Settings::default().effective_effects(true);
    game.apply(&"zone:fire@14,5,0".parse().expect("an action"));
    fire.update(&game, look(), &at(1.0), &still, &[]);
    let grid = grid_over(&game);
    fire.place(
        &grid,
        (game.world.content(), &GAME.3),
        |_| 0,
        Palette::default(),
        &still,
    );
    assert!(fire.cells.is_empty() && fire.shown().is_empty());
    assert_eq!(fire.pack(true, false), Burn::default());
    assert!(fire.flames(LIT));
}

/// A burnt-out cell stays in the field, drawn as what it left, while its embers cool, then
/// leaves it.
#[test]
fn a_burnt_out_cell_cools_and_leaves_the_field() {
    let (mut game, mut fire, mut now) = alight();
    while fire.cells.get(&LIT).is_some_and(|c| fire.d < c.out) {
        game.apply(&"wait".parse().expect("an action"));
        for k in 0..8 {
            fire.update(&game, look(), &at(now + 0.1 * k as f32), &effects(), &[]);
            let e = fire.cells[&LIT];
            assert!(e.hold() <= e.release(), "{e:?}");
        }
        now += 10.0;
    }
    assert!(game.world.perception().blaze(LIT).is_none(), "out");
    assert!(fire.cells.contains_key(&LIT), "cooling");
    for _ in 0..10 {
        game.apply(&"wait".parse().expect("an action"));
        fire.update(&game, look(), &at(now), &effects(), &[]);
        fire.update(&game, look(), &at(now + 1.0), &effects(), &[]);
        now += 10.0;
    }
    assert!(
        !fire.cells.contains_key(&LIT),
        "cooled, it leaves the field"
    );
}

/// No standing flames on a burning cell in the field (the mask paints its fire); all of them
/// on a cell outside it.
#[test]
fn no_standing_flames_in_the_field() {
    let (_, fire, _) = alight();
    assert!(!fire.flames(LIT));
    assert!(fire.flames(Pos::new(0, 0)));
}

/// Only what the player sees is in the field: a big fire spreading over cells in sight and out
/// of it (the courtyard's unseen corners) puts none of the unseen or remembered cells in it,
/// nor draws any of them other than as the game has them.
#[test]
fn only_cells_in_sight_are_in_the_field() {
    let mut game = courtyard();
    let mut fire = Fire::default();
    game.apply(&"zone:fire@22,9,8".parse().expect("an action"));
    for k in 0..6 {
        game.apply(&"wait".parse().expect("an action"));
        fire.update(&game, look(), &at(10.0 * k as f32), &effects(), &[]);
        fire.update(&game, look(), &at(10.0 * k as f32 + 0.25), &effects(), &[]);
        let view = game.world.perception();
        assert!(!view.blazes().is_empty(), "the fire is in sight");
        for p in fire.cells.keys().chain(fire.shown().iter().map(|(p, _)| p)) {
            assert!(
                matches!(view.cell(*p), CellView::Visible(_)),
                "{p:?} is in the field but not in sight"
            );
        }
    }
}

/// The courtyard's grass set alight around `14,7`, which reaches a bush that burns long after
/// the grass around it: the game, the fire, and the visual time of the last update.
fn bush_fire() -> (Tracked<Game>, Fire, f32) {
    let mut game = courtyard();
    let mut fire = Fire::default();
    fire.update(&game, look(), &at(0.0), &effects(), &[]);
    game.apply(&"zone:fire@14,7,1".parse().expect("an action"));
    fire.update(&game, look(), &at(10.0), &effects(), &[]);
    (game, fire, 10.0)
}

/// Turns pass (one a visual ten seconds) until the fire is out and its field empty, at most
/// `turns`; `each` sees the field before and after every update.
fn burn_out(
    (game, fire, now): (&mut Tracked<Game>, &mut Fire, &mut f32),
    turns: usize,
    mut each: impl FnMut(&Tracked<Game>, &Fire, &std::collections::BTreeMap<Pos, Entry>),
) {
    for _ in 0..turns {
        game.apply(&"wait".parse().expect("an action"));
        *now += 10.0;
        let before = fire.cells.clone();
        fire.update(game, look(), &at(*now), &effects(), &[]);
        each(game, fire, &before);
        if game.world.perception().blazes().is_empty() && fire.cells.is_empty() {
            break;
        }
    }
}

/// A burnt-out cell stays in the field, a burning cell, while a cell around it still burns or
/// cools, however long ago it cooled itself: the mask reads its burn-out between it and
/// its neighbours, so its pixels by a slower fire burn on with it and would vanish at once if it
/// left the field. The courtyard's fire reaches a bush, which burns long after the grass around
/// it.
#[test]
fn a_cooled_cell_stays_while_a_neighbour_burns() {
    let (mut game, mut fire, mut now) = bush_fire();
    let look = look();
    let linger = f64::from(look.fray + look.settle + look.cooling);
    let mut held = 0;
    burn_out(
        (&mut game, &mut fire, &mut now),
        200,
        |game, fire, before| {
            let view = game.world.perception();
            let start = fire.clock.from;
            for (&p, e) in before {
                let burnt = matches!(e.kind, Kind::Burning { .. })
                    && view.blaze(p).is_none()
                    && matches!(view.cell(p), CellView::Visible(_));
                if burnt && Dir::ALL.iter().any(|&d| view.blaze(p.step(d)).is_some()) {
                    let kept = fire.cells.get(&p).map(|e| e.kind);
                    assert!(
                        matches!(kept, Some(Kind::Burning { .. })),
                        "{p:?} left beside a fire: {kept:?}"
                    );
                    held += usize::from(e.out.max(e.release()) + linger <= start);
                }
            }
        },
    );
    assert!(
        held > 0,
        "no cell cooled beside a fire: the test shows nothing"
    );
}

/// Once the whole fire has cooled, the field is empty.
#[test]
fn nothing_is_left_once_the_bush_fire_has_cooled() {
    let (mut game, mut fire, mut now) = bush_fire();
    burn_out((&mut game, &mut fire, &mut now), 200, |_, _, _| {});
    assert!(
        game.world.perception().blazes().is_empty(),
        "the fire is out"
    );
    assert!(fire.cells.is_empty());
}

/// A fire through the forest's grass and trees, which burn five times as long: a cell
/// still burning is released (drawn as what the fire leaves, painted whole) no sooner than
/// `apart` (and the noise's `fray`) before its own burn-out, so a tree burns on as a burning
/// tree, not as what it leaves under a flat front; and once out, nothing is left. That the
/// grass by a tree burns out with the grass is the mask's read, checked on the GPU
/// (`a_cell_beside_a_slower_one_burns_out_with_itself` in the engine's `burn_tests.rs`).
/// The forest set alight at `30,21`, the ranger fire-proof so they outlive the blaze around them
/// (their hit points are their race's alone, too few to walk through it): the game,
/// the fire, and the visual time of the last update.
fn forest_fire() -> (Tracked<Game>, Fire, f32) {
    let content = crate::test_support::CONTENT.clone();
    let world = World::new(content, "forest", None).expect("a run");
    let mut game = Tracked::new(Game::from_world(world, "fire".into()));
    let mut fire = Fire::default();
    fire.update(&game, look(), &at(0.0), &effects(), &[]);
    game.apply(&"afflict:warmed".parse().expect("an action"));
    game.apply(&"zone:fire@30,21,0".parse().expect("an action"));
    (game, fire, 0.0)
}

#[test]
fn a_fire_through_trees_leaves_no_front_behind() {
    let (mut game, mut fire, mut now) = forest_fire();
    let look = look();
    let (apart, fray) = (f64::from(look.apart), f64::from(look.fray));
    let tree = game.world.content().terrain_id("tree").expect("trees");
    // A tree in any phase of its year (bare in Darkening, `leaves.rs`).
    let content = game.world.content().clone();
    let is_tree = |t| (content.terrain(t).leaves.as_ref()).is_some_and(|y| y.own == tree);
    let (mut trees, mut by_trees) = (0, 0);
    for _ in 0..40 {
        game.apply(&"wait".parse().expect("an action"));
        now += 10.0;
        fire.update(&game, look, &at(now), &effects(), &[]);
        let view = game.world.perception();
        for (&p, e) in &fire.cells {
            let Kind::Burning { from, .. } = e.kind else {
                continue;
            };
            if view.blaze(p).is_some() {
                assert!(
                    e.release() >= e.out - apart - fray || e.release() == e.hold(),
                    "{p:?} released long before it burns out: {e:?}"
                );
                trees += usize::from(is_tree(from));
            } else {
                let slow = |d: &Dir| {
                    fire.cells
                        .get(&p.step(*d))
                        .is_some_and(|n| n.out > e.out + apart)
                };
                by_trees += usize::from(Dir::ALL.iter().any(slow));
            }
        }
    }
    assert!(
        trees > 0 && by_trees > 0,
        "no tree burnt beside burnt grass: the test shows nothing"
    );
}

/// Once the forest's fire is out, nothing is left of it.
#[test]
fn nothing_is_left_once_the_forest_fire_has_cooled() {
    let (mut game, mut fire, mut now) = forest_fire();
    burn_out((&mut game, &mut fire, &mut now), 1040, |_, _, _| {});
    assert!(
        game.world.perception().blazes().is_empty(),
        "the fire is out"
    );
    assert!(fire.cells.is_empty());
}
