//! The minster generator (#1837, #2690, `minster.rs`) on Fennmynster's floors: snapshots of its
//! first, fourth, and bottom floor; every floor connected, the stairs joined without deep water;
//! the central room with its altar of the floor's faith and its four corridors joined dry; the
//! sunken crypt stamped whole in one quarter; the water rising and the plan falling with depth;
//! and the parameters' line from the first floor to the bottom.

use super::tests::describe;
use super::*;
use crate::content::ContentFiles;
use proptest::prelude::*;
use std::collections::VecDeque;
use std::sync::{Arc, LazyLock};

static CONTENT: LazyLock<Arc<Content>> =
    LazyLock::new(|| Arc::new(Content::load(&ContentFiles::builtin()).expect("builtin content")));

fn level(seed: u64, depth: u32) -> LevelTemplate {
    let id = format!("fennmynster:{depth}");
    generate(&CONTENT, ("ascmearc", seed), &id, Some("ascmearc")).expect("generates")
}

fn terrain(id: &str) -> TerrainId {
    CONTENT.terrain_id(id).expect(id)
}

fn stairs(level: &LevelTemplate, dir: StairsDir) -> Option<Pos> {
    (level.stairs.iter()).find(|s| s.dir == dir).map(|s| s.pos)
}

/// Steps from `from` over walkable cells and doors (never deep water), 4-connected.
fn reached(level: &LevelTemplate, from: Pos) -> Grid<bool> {
    let t = &level.terrain;
    let passable = |p: Pos| {
        level.secrets.contains_key(&p)
            || t.get(p).is_some_and(|t| {
                let def = CONTENT.terrain(*t);
                def.walkable || def.is_closed_door()
            })
    };
    let mut seen = Grid::new(t.width(), t.height(), false);
    seen.set(from, true);
    let mut queue = VecDeque::from([from]);
    while let Some(p) = queue.pop_front() {
        for d in CARDINALS {
            let q = p.step(d);
            if seen.get(q) == Some(&false) && passable(q) {
                seen.set(q, true);
                queue.push_back(q);
            }
        }
    }
    seen
}

/// The share (percent) of the floor's walkable cells and deep water that is water.
fn water_share(level: &LevelTemplate) -> u32 {
    let wet = [
        terrain("shallow_water"),
        terrain("deep_water"),
        terrain("running_water"),
    ];
    let (mut water, mut open) = (0, 0);
    for (_, t) in level.terrain.iter() {
        if CONTENT.terrain(*t).walkable || *t == wet[1] {
            open += 1;
            water += u32::from(wet.contains(t));
        }
    }
    water * 100 / open.max(1)
}

/// How many cells of rubble, marsh, and reeds the floor has.
fn ruin_count(level: &LevelTemplate) -> usize {
    let ruin = [terrain("rubble"), terrain("marsh"), terrain("reeds")];
    (level.terrain.iter())
        .filter(|(_, t)| ruin.contains(t))
        .count()
}

#[test]
fn first_fourth_and_bottom_floor_snapshots() {
    for depth in [1, 4, 8] {
        insta::assert_snapshot!(
            format!("minster_seed_1_depth_{depth}"),
            describe(&level(1, depth))
        );
    }
}

#[test]
fn the_parameters_run_from_the_first_floor_to_the_bottom() {
    // The ramps of data/generators.toml over Fennmynster's eight floors (`content/generator.rs`).
    let def = CONTENT.dungeon("fennmynster").expect("Fennmynster");
    let at = |depth| match &def.plan(depth).expect("a floor").generator {
        Generator::Minster(p) => (p.flood, p.ruin),
        g => panic!("{g:?}"),
    };
    assert_eq!(at(1), (10, 5));
    assert_eq!(at(8), (85, 70));
    for depth in 2..=8 {
        assert!(at(depth).0 > at(depth - 1).0, "{depth}");
        assert!(at(depth).1 > at(depth - 1).1, "{depth}");
    }
}

#[test]
fn the_water_rises_and_the_plan_falls_with_depth() {
    let seeds = 1..=8;
    let mean = |depth: u32, f: &dyn Fn(&LevelTemplate) -> usize| {
        seeds.clone().map(|s| f(&level(s, depth))).sum::<usize>() / 8
    };
    let water = |d| mean(d, &|l| water_share(l) as usize);
    let ruin = |d| mean(d, &ruin_count);
    let (w1, w4, w8) = (water(1), water(4), water(8));
    assert!(w1 < w4 && w4 < w8, "water {w1}% {w4}% {w8}%");
    assert!(w1 <= 15, "the top keeps mostly dry: {w1}%");
    assert!(w8 >= 50, "the bottom stands in water: {w8}%");
    let (r1, r8) = (ruin(1), ruin(8));
    assert!(r1 * 3 < r8, "ruin {r1} {r8}");
    // Deep water only from the middle floors down.
    let deep = terrain("deep_water");
    for seed in 1..=8 {
        let top = level(seed, 1);
        assert!(!top.terrain.cells().contains(&deep), "seed {seed}");
    }
}

/// Whether `p` is open and dry in `level`: not its rock and not deep water (a chest, candles, or
/// a sconce may stand in the way: they are walked round).
fn dry(level: &LevelTemplate, p: Pos) -> bool {
    let (deep, rock) = (terrain("deep_water"), level.terrain.get(Pos::new(0, 0)));
    (level.terrain.get(p)).is_some_and(|t| *t != deep && Some(t) != rock)
}

/// The four corridors from `at`: each way, the cells walked dry from it in a straight line, and
/// the share (percent) of the cells either side of that line walked dry too (three wide).
fn corridors(level: &LevelTemplate, at: Pos) -> [(i32, i32); 4] {
    [Dir::N, Dir::E, Dir::S, Dir::W].map(|d| {
        let side = match d {
            Dir::N | Dir::S => Dir::E,
            _ => Dir::S,
        };
        let (mut p, mut length, mut wide) = (at, 0, 0);
        while dry(level, p.step(d)) {
            p = p.step(d);
            length += 1;
            wide += i32::from(dry(level, p.step(side)))
                + i32::from(dry(level, p.step(side.opposite())));
        }
        (length, wide * 50 / length.max(1))
    })
}

/// The central room's altar: the one altar the four corridors run from (`None` if none does).
fn centre(level: &LevelTemplate) -> Option<Pos> {
    let (w, h) = (level.terrain.width(), level.terrain.height());
    let ends = [h / 2 - 8, w / 2 - 12, h / 2 - 8, w / 2 - 12];
    let mut found = (level.altars.keys().copied()).filter(|at| {
        let ways = corridors(level, *at);
        (ways.iter().zip(ends)).all(|(&(length, wide), end)| length >= end && wide >= 90)
    });
    let at = found.next()?;
    found.next().is_none().then_some(at)
}

#[test]
fn the_central_room_holds_the_floors_altar_and_four_corridors_run_from_it() {
    let faith = |id: &str| CONTENT.faiths().id(id);
    for seed in 1..=6 {
        for depth in 1..=8 {
            let floor = level(seed, depth);
            let at = centre(&floor).unwrap_or_else(|| {
                let ways: Vec<_> = (floor.altars.keys())
                    .map(|a| (*a, corridors(&floor, *a)))
                    .collect();
                panic!("seed {seed} depth {depth}: {ways:?}")
            });
            let (w, h) = (floor.terrain.width(), floor.terrain.height());
            assert!(
                (at.x - w / 2).abs() <= 4 && (at.y - h / 2).abs() <= 2,
                "{at}"
            );
            let want = if depth < 5 { "mynster" } else { "dark" };
            let record = floor.altars[&at];
            assert_eq!(record.faith, faith(want), "seed {seed} depth {depth}");
            // The corridors reach within a few cells of the edge: north and south within 6, east
            // and west within 8, one of these past its end at its sunk drain.
            let [n, e, s, west] = corridors(&floor, at).map(|(length, _)| length);
            assert!(
                at.y - n <= 6 && at.y + s >= h - 7,
                "seed {seed} depth {depth}"
            );
            assert!(
                at.x - west <= 8 && at.x + e >= w - 9,
                "seed {seed} depth {depth}"
            );
            // Joined dry to the up stairs.
            let up = stairs(&floor, StairsDir::Up).expect("up stairs");
            assert!(reached(&floor, up)[at], "seed {seed} depth {depth}");
        }
    }
}

/// Every floor is made on its first attempt: a cloister left out as rock takes its arcade with
/// it (a pillar left behind fell to rubble that no way reaches, and `rejoin` refused the floor).
#[test]
fn every_floor_is_made_on_its_first_attempt() {
    for seed in 1..=12 {
        for depth in 1..=8 {
            let id = format!("fennmynster:{depth}");
            let at = ("ascmearc", seed);
            let (made, effort) = generate_measured(&CONTENT, at, &id, Default::default());
            assert!(made.is_ok(), "seed {seed} depth {depth}");
            assert_eq!(effort.attempts, 1, "seed {seed} depth {depth}");
        }
    }
}

/// The sunken crypt on the bottom, cell for cell as its file draws it (it may not turn).
#[test]
fn the_sunken_crypt_is_stamped_whole_on_the_bottom() {
    let v = (CONTENT.vaults().iter())
        .find(|v| v.id() == "sunken_crypt")
        .expect("the sunken crypt");
    let map = &v.template.terrain;
    for seed in 1..=8 {
        let bottom = level(seed, 8);
        let t = &bottom.terrain;
        let found = (0..t.height() - map.height())
            .flat_map(|y| (0..t.width() - map.width()).map(move |x| Pos::new(x, y)))
            .find(|at| {
                map.iter()
                    .all(|(p, cell)| t.get(Pos::new(at.x + p.x, at.y + p.y)) == Some(cell))
            });
        let at = found.expect("the crypt whole");
        // In one quarter: clear of both lines of corridors through the central room.
        let c = centre(&bottom).expect("the central room");
        let xs = [at.x, at.x + map.width() - 1];
        let ys = [at.y, at.y + map.height() - 1];
        let off =
            |v: [i32; 2], c: i32| v.iter().all(|&v| v < c - 2) || v.iter().all(|&v| v > c + 2);
        assert!(
            off(xs, c.x) && off(ys, c.y),
            "seed {seed}: {at} in a quarter"
        );
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// Every floor: every walkable cell and door reached from the up stairs (but a sealed room's), and the down stairs
    /// reached from it over walkable cells and doors alone: never through deep water.
    #[test]
    fn every_floor_is_joined_without_a_swim(seed: u64) {
        let deep = terrain("deep_water");
        for depth in 1..=8 {
            let floor = level(seed, depth);
            let up = stairs(&floor, StairsDir::Up).expect("up stairs");
            let seen = reached(&floor, up);
            if let Some(down) = stairs(&floor, StairsDir::Down) {
                prop_assert!(seen[down], "depth {}: the down stairs", depth);
            }
            for (p, t) in floor.terrain.iter() {
                let def = CONTENT.terrain(*t);
                // A greater treasure room is reached by breaking its breach (`connect::validate`).
                let sealed = (floor.rooms.iter()).any(|r| r.breach.is_some() && r.contains(p));
                if (def.walkable || def.is_closed_door()) && !sealed {
                    prop_assert!(seen[p], "depth {}: {} cut off", depth, p);
                }
                prop_assert!(!seen[p] || *t != deep);
            }
        }
    }
}
