//! The tower kind (`content/tower.rs`, `tower.rs`): the showcase's test tower, four floors
//! (`campaigns/showcase/data/dungeons/tower_climb.toml`): its two generated floors on the
//! clearing's footprint, their stairs swapped (up to climb), their traps hidden, and a climb to the
//! top and back down that replays exactly.

use super::floors_tests::{Made, swept};
use super::tests::describe;
use super::*;
use crate::World;
use crate::action::Action;
use crate::content::{Tower, tower as kind};
use crate::test_support::{CONTENT, replays_and_saves, stand_at};
use ascmearc_floors::search::pieces;

const BRANCH: &str = "tower_climb_floors";

fn tower() -> &'static Tower {
    let def = CONTENT.dungeon(BRANCH).expect("the test tower");
    def.tower.as_ref().expect("a tower")
}

fn floor(seed: u64, depth: u32) -> LevelTemplate {
    let id = format!("{BRANCH}:{depth}");
    generate(&CONTENT, ("showcase", seed), &id, None).expect("generates")
}

fn terrain(id: &str) -> TerrainId {
    CONTENT.terrain_id(id).expect("terrain")
}

#[test]
fn snapshots_of_the_two_floors() {
    insta::assert_snapshot!("tower_seed_1_depth_1", describe(&floor(1, 1)));
    insta::assert_snapshot!("tower_seed_1_depth_2", describe(&floor(1, 2)));
    let drytorr = generate(&CONTENT, ("ascmearc", 1), "drytorr_tower:1", None);
    insta::assert_snapshot!(
        "drytorr_seed_1_depth_1",
        describe(&drytorr.expect("generates"))
    );
}

/// Whether `p` lies in the tower `t`, its ring wall included.
fn within(t: &Tower, p: Pos) -> bool {
    (t.min.x..=t.max.x).contains(&p.x) && (t.min.y..=t.max.y).contains(&p.y)
}

#[test]
fn every_floor_stands_on_the_footprint_under_the_sky() {
    let t = tower();
    let [wall, window, outside] = [kind::WALL, kind::WINDOW, kind::OUTSIDE].map(terrain);
    for f in swept(BRANCH) {
        assert_eq!(f.level.kind, LevelKind::Outdoor, "{}", f.level.id);
        for (p, &cell) in f.level.terrain.iter() {
            let across = [t.min.x, t.max.x].contains(&p.x);
            let along = [t.min.y, t.max.y].contains(&p.y);
            let stands = match (within(t, p), across, along) {
                (false, ..) => cell == outside,
                (_, true, true) => cell == wall,
                (_, false, false) => cell != outside,
                _ => cell == wall || cell == window,
            };
            assert!(stands, "{} seed {}: {p}", f.level.id, f.seed);
        }
        assert!(f.level.terrain.cells().contains(&window), "{}", f.level.id);
    }
}

/// The `>` on the cell of the `<` below, the `<` at the far corner: up to climb.
#[test]
fn a_tower_floor_s_stairs_are_swapped() {
    let climb = [
        "tower_climb",
        "tower_climb_floors:1",
        "tower_climb_floors:2",
        "tower_climb_top",
    ];
    for f in swept(BRANCH) {
        let (down, up) = tower().stairs_at(f.depth).expect("stairs");
        let depth = f.depth as usize;
        let mut stairs: Vec<_> = (f.level.stairs.iter())
            .map(|s| (s.dir == StairsDir::Up, s.pos, s.to.map(String::from)))
            .collect();
        stairs.sort_unstable();
        let to = |i: usize| Some(climb[i].to_string());
        let want = [(false, down, to(depth - 1)), (true, up, to(depth + 1))];
        assert_eq!(stairs, want, "{} seed {}", f.level.id, f.seed);
    }
}

/// The rooms and halls of tower floor `f` inside `t`: the stretches of floor its doorways (a
/// door, or a gap with wall or window on two opposite sides) part, each a count of cells.
fn rooms(f: &Made, t: &Tower) -> Vec<usize> {
    let grid = &f.level.terrain;
    let shell = [terrain(kind::WALL), terrain(kind::WINDOW)];
    let walled = |p: Pos| grid.get(p).is_some_and(|c| shell.contains(c));
    let doorway = |p: Pos| {
        CONTENT.terrain(grid[p]).is_door()
            || (walled(p.step(Dir::W)) && walled(p.step(Dir::E)))
            || (walled(p.step(Dir::N)) && walled(p.step(Dir::S)))
    };
    let inside = |p: Pos| within(t, p) && CONTENT.terrain(grid[p]).walkable && !doorway(p);
    (pieces(grid.width(), grid.height(), inside, &CARDINALS).iter())
        .map(Vec::len)
        .collect()
}

#[test]
fn the_inside_is_parted_into_rooms_and_halls() {
    for f in swept(BRANCH).chain(swept("drytorr_tower")) {
        let sizes = rooms(f, f.def.tower.as_ref().expect("a tower"));
        assert!(
            sizes.len() >= 2,
            "{} seed {}: {sizes:?}",
            f.level.id,
            f.seed
        );
        assert!(
            sizes.iter().all(|&n| n >= 6),
            "{} seed {}: {sizes:?}",
            f.level.id,
            f.seed
        );
    }
}

/// A run of the test tower's clearing; then, for each `(cell, action)`, the player put on
/// `cell` takes `action`, and `check` sees where it led.
fn climb(steps: &[(Pos, Action)], mut check: impl FnMut(usize, &World)) {
    let mut w = World::new(CONTENT.clone(), "tower_climb", None).expect("a run");
    for (i, (at, action)) in steps.iter().enumerate() {
        stand_at(&mut w, *at);
        w.apply(action);
        check(i, &w);
    }
}

/// Up from the clearing's `<`, through both floors, to the top: each `<` arrives on the `>` of
/// the floor above.
#[test]
fn each_up_stair_arrives_on_the_down_stair_of_the_floor_above() {
    let t = tower();
    let (one, two) = (t.stairs_at(1).expect("1"), t.stairs_at(2).expect("2"));
    let steps = [
        (t.stairs[0], Action::Ascend),
        (one.1, Action::Ascend),
        (two.1, Action::Ascend),
    ];
    let want = [
        (format!("{BRANCH}:1"), "The Test Tower 2", one.0),
        (format!("{BRANCH}:2"), "The Test Tower 3", two.0),
        ("tower_climb_top".to_string(), "", t.stairs[2]),
    ];
    climb(&steps, |i, w| {
        let (id, name, at) = &want[i];
        assert_eq!(w.perception().level_id(), id);
        if !name.is_empty() {
            assert_eq!(crate::test_support::level_name(w), *name);
        }
        assert_eq!(w.player_pos(), *at, "arrived on the `>`");
    });
}

/// Down from the top: each `>` arrives on the `<` of the floor below.
#[test]
fn each_down_stair_arrives_on_the_up_stair_of_the_floor_below() {
    let t = tower();
    let mut w = World::new(CONTENT.clone(), "tower_climb", None).expect("a run");
    crate::test_support::run(&mut w, "travel:tower_climb_top");
    let steps = [
        (format!("{BRANCH}:2"), t.stairs[2]),
        (format!("{BRANCH}:1"), t.stairs[1]),
        ("tower_climb".to_string(), t.stairs[0]),
    ];
    // The stairs stand over each other: a floor's `>` on the cell of the `<` of the floor below.
    for (id, at) in steps {
        stand_at(&mut w, at);
        w.apply(&Action::Descend);
        assert_eq!(w.perception().level_id(), id);
        assert_eq!(w.player_pos(), at, "arrived on the `<`");
    }
}

#[test]
fn a_trip_down_and_up_the_tower_replays_and_saves() {
    let w = World::new(CONTENT.clone(), "tower_climb", None).expect("a run");
    let (w, _) = replays_and_saves(w, &format!("travel:{BRANCH}:1 descend ascend"));
    assert_eq!(w.perception().level_id(), format!("{BRANCH}:1"));
}
