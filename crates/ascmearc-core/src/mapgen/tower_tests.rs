//! The tower kind (#1783; `content/tower.rs`, `tower.rs`): the showcase's test tower, four floors
//! (`campaigns/showcase/data/dungeons/tower_climb.toml`): its two generated floors on the
//! clearing's footprint, their stairs swapped (up to climb), their traps hidden, and a climb to the
//! top and back down that replays exactly.

use super::tests::describe;
use super::*;
use crate::World;
use crate::action::Action;
use crate::content::{Tower, tower as kind};
use crate::replay::Replay;
use crate::test_support::stand_at;
use std::collections::{BTreeSet, VecDeque};

const BRANCH: &str = "tower_climb_floors";

fn tower() -> &'static Tower {
    let def = CONTENT.dungeon(BRANCH).expect("the test tower");
    def.tower.as_ref().expect("a tower")
}

static CONTENT: std::sync::LazyLock<std::sync::Arc<Content>> =
    std::sync::LazyLock::new(crate::test_support::builtin);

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

#[test]
fn the_branch_is_fitted_to_its_clearing() {
    let def = CONTENT.dungeon(BRANCH).expect("the test tower");
    let t = tower();
    assert_eq!(
        (t.floors, def.depth),
        (4, 2),
        "floors 2 and 3 are generated"
    );
    assert_eq!((t.min, t.max), (Pos::new(14, 4), Pos::new(33, 15)));
    // The clearing's `<`, then each floor's `<` in the far corner from its `>`.
    assert_eq!(
        t.stairs,
        [Pos::new(31, 13), Pos::new(15, 5), Pos::new(32, 14)]
    );
    for depth in 1..=2 {
        let plan = def.plan(depth).expect("a floor");
        assert_eq!(
            (plan.generator.kind(), plan.width, plan.height),
            (GeneratorKind::Tower, 48, 20)
        );
    }
    assert_eq!(
        def.level_name(1),
        "The Test Tower 2",
        "the clearing is floor 1"
    );
    assert_eq!(
        def.plan(1).expect("a floor").ores.as_deref(),
        Some(&[][..]),
        "nothing is mined"
    );
}

#[test]
fn every_floor_stands_on_the_footprint_with_its_stairs_swapped() {
    let t = tower();
    let (wall, floor_t, window, outside) = (
        terrain(kind::WALL),
        terrain(kind::FLOOR),
        terrain(kind::WINDOW),
        terrain(kind::OUTSIDE),
    );
    let inside = |p: Pos| p.x >= t.min.x && p.x <= t.max.x && p.y >= t.min.y && p.y <= t.max.y;
    let ring = |p: Pos| {
        inside(p) && (p.x == t.min.x || p.x == t.max.x || p.y == t.min.y || p.y == t.max.y)
    };
    for seed in 1..=12 {
        for depth in 1..=2 {
            let level = floor(seed, depth);
            let at = format!("seed {seed} depth {depth}");
            assert_eq!(level.kind, LevelKind::Outdoor, "{at}");
            assert_eq!((level.terrain.width(), level.terrain.height()), (48, 20));
            let mut windows = 0;
            for (p, &cell) in level.terrain.iter() {
                if !inside(p) {
                    assert_eq!(cell, outside, "{at}: {p} outside the tower");
                } else if ring(p) {
                    assert!(cell == wall || cell == window, "{at}: {p} on the ring");
                    let corner =
                        (p.x == t.min.x || p.x == t.max.x) && (p.y == t.min.y || p.y == t.max.y);
                    assert!(!(corner && cell == window), "{at}: a window at a corner");
                    windows += usize::from(cell == window);
                }
            }
            assert!(windows >= 8, "{at}: {windows} windows");
            // The `>` on the cell of the `<` below, the `<` at the far corner; up to climb.
            let (down, up) = t.stairs_at(depth).expect("stairs");
            let to = |dir| {
                let s = (level.stairs.iter())
                    .find(|s| s.dir == dir)
                    .expect("stairs");
                (s.pos, s.to.map(String::from).expect("leads somewhere"))
            };
            let below = if depth == 1 {
                "tower_climb".into()
            } else {
                format!("{BRANCH}:1")
            };
            let above = if depth == 2 {
                "tower_climb_top".into()
            } else {
                format!("{BRANCH}:2")
            };
            assert_eq!(to(StairsDir::Down), (down, below), "{at}");
            assert_eq!(to(StairsDir::Up), (up, above), "{at}");
            assert_eq!(level.stairs.len(), 2, "{at}");
            // Every trap hidden, on the floor, never beside the stairs.
            assert!(
                (3..=5).contains(&level.traps.len()),
                "{at}: {}",
                level.traps.len()
            );
            for (p, trap) in &level.traps {
                assert!(!trap.known, "{at}: a trap at {p} shows");
                assert_eq!(level.terrain[*p], floor_t, "{at}: {p}");
                assert!(down.chebyshev(*p) > 1 && up.chebyshev(*p) > 1, "{at}: {p}");
            }
            assert!(
                level.creatures.is_empty(),
                "{at}: no danger, nobody lives here"
            );
        }
    }
}

/// The rooms and halls of tower floor `level` inside `t`: the stretches of floor its doorways (a
/// door, or a gap with wall or window on two opposite sides) part, each a count of cells; panics unless
/// every cell is reached from the `>`, doors and doorways passed.
fn rooms(level: &LevelTemplate, t: &Tower, at: &str) -> Vec<usize> {
    let (lo, hi) = t.interior();
    let shell = [terrain(kind::WALL), terrain(kind::WINDOW)];
    let passable = |p: Pos| {
        let def = CONTENT.terrain(level.terrain[p]);
        def.walkable || def.is_closed_door()
    };
    let walled = |p: Pos| level.terrain.get(p).is_some_and(|c| shell.contains(c));
    let doorway = |p: Pos| {
        CONTENT.terrain(level.terrain[p]).is_door()
            || (walled(p.step(Dir::W)) && walled(p.step(Dir::E)))
            || (walled(p.step(Dir::N)) && walled(p.step(Dir::S)))
    };
    let cells: BTreeSet<Pos> = (lo.y..=hi.y)
        .flat_map(|y| (lo.x..=hi.x).map(move |x| Pos::new(x, y)))
        .filter(|p| passable(*p))
        .collect();
    let fill = |from: Pos, through: &dyn Fn(Pos) -> bool| {
        let mut seen = BTreeSet::from([from]);
        let mut queue = VecDeque::from([from]);
        while let Some(p) = queue.pop_front() {
            for dir in [Dir::N, Dir::E, Dir::S, Dir::W] {
                let q = p.step(dir);
                if cells.contains(&q) && through(q) && seen.insert(q) {
                    queue.push_back(q);
                }
            }
        }
        seen
    };
    let (down, _) = t.stairs_at(1).expect("stairs");
    let down = (level.stairs.iter())
        .find(|s| s.dir == StairsDir::Down)
        .map_or(down, |s| s.pos);
    assert_eq!(fill(down, &|_| true), cells, "{at}: every cell is reached");
    let mut left: BTreeSet<Pos> = cells.iter().copied().filter(|p| !doorway(*p)).collect();
    let mut sizes = Vec::new();
    while let Some(&p) = left.first() {
        let room = fill(p, &|q| !doorway(q));
        left.retain(|q| !room.contains(q));
        sizes.push(room.len());
    }
    sizes
}

#[test]
fn the_inside_is_rooms_and_halls_every_one_reached() {
    let t = tower();
    for seed in 1..=4 {
        for depth in 1..=2 {
            let at = format!("seed {seed} depth {depth}");
            let sizes = rooms(&floor(seed, depth), t, &at);
            assert!(sizes.len() >= 2, "{at}: {sizes:?}");
            assert!(sizes.iter().all(|&n| n >= 6), "{at}: {sizes:?}");
        }
    }
}

/// Drȳtorr's floors (#1823), on its big footprint: many rooms and halls.
#[test]
fn drytorrs_floors_are_many_rooms_and_halls() {
    let def = CONTENT.dungeon("drytorr_tower").expect("Drȳtorr");
    let t = def.tower.as_ref().expect("a tower");
    for (seed, depth, level) in drytorr_floors() {
        let at = format!("seed {seed} depth {depth}");
        let sizes = rooms(&level, t, &at);
        assert!((5..=24).contains(&sizes.len()), "{at}: {sizes:?}");
        assert!(sizes.iter().all(|&n| n >= 6), "{at}: {sizes:?}");
    }
}

/// Drȳtorr's two floors for a few seeds.
fn drytorr_floors() -> Vec<(u64, u32, LevelTemplate)> {
    (1..=3)
        .flat_map(|seed| {
            (1..=2).map(move |depth| {
                let id = format!("drytorr_tower:{depth}");
                let level = generate(&CONTENT, ("ascmearc", seed), &id, None).expect("generates");
                (seed, depth, level)
            })
        })
        .collect()
}

#[test]
fn drytorrs_floors_lay_five_to_eight_traps() {
    for (seed, depth, level) in drytorr_floors() {
        // The floor's traps; a chest's own (by the floor's item level, its danger) aside.
        let laid = (level.traps.keys())
            .filter(|p| !level.chests.contains_key(p))
            .count();
        assert!((5..=8).contains(&laid), "seed {seed} depth {depth}: {laid}");
    }
}

#[test]
fn the_same_seed_makes_the_same_floor() {
    for depth in 1..=2 {
        let (a, b) = (floor(7, depth), floor(7, depth));
        assert_eq!(describe(&a), describe(&b));
        assert_eq!(a.traps, b.traps);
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
fn a_trip_down_and_up_the_tower_replays_exactly() {
    let mut w = World::new(CONTENT.clone(), "tower_climb", None).expect("a run");
    let mut replay = Replay::new(&w);
    let actions = format!("travel:{BRANCH}:1 descend ascend");
    for action in crate::action::parse_actions(&actions).expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    assert_eq!(w.perception().level_id(), format!("{BRANCH}:1"));
    let verified = Replay::from_json(&replay.to_json())
        .expect("json")
        .run(CONTENT.clone())
        .expect("the replay verifies");
    assert_eq!(verified.state_hash(), w.state_hash());
}
