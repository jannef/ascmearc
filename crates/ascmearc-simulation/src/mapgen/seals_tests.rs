//! The seal planner and validator (`seals.rs`) on Grundlēas's fifth floor, its seal puzzle: the
//! puzzle's properties checked by a walk of this file's own, as the player moves (eight ways, a
//! gate opened from its inner side by [`SealGate::from_inside`]), and the validator refusing floors
//! made to break them.

use super::*;
use crate::content::CreatureSpawn;
use crate::magic::loot::Finder;
use crate::mapgen::floors_tests::{Made, swept};
use crate::mapgen::{ascii, generate, generate_measured, graph};
use crate::test_support::CONTENT;
use std::collections::VecDeque;

const PUZZLE: &str = "grundleas:5";

fn puzzle(seed: u64) -> LevelTemplate {
    generate(&CONTENT, ("ascmearc", seed), PUZZLE, None).expect("the puzzle floor generates")
}

fn up(level: &LevelTemplate) -> Pos {
    (level.stairs.iter())
        .find(|s| s.dir == StairsDir::Up)
        .map(|s| s.pos)
        .expect("a <")
}

/// A cell the player may stand on or pass: walkable, a door, a secret door.
fn ground(level: &LevelTemplate, p: Pos) -> bool {
    level.secrets.contains_key(&p)
        || level.terrain.get(p).is_some_and(|t| {
            let def = CONTENT.terrain(*t);
            def.walkable || def.is_closed_door()
        })
}

/// The cells reached from `from` walking eight ways over ground, through a gate only once it is
/// in `open`, or from its inner side when `leave` (a gate opens from inside to anyone).
fn walk(level: &LevelTemplate, from: Pos, open: &BTreeSet<Pos>, leave: bool) -> Grid<bool> {
    let (w, h) = (level.terrain.width(), level.terrain.height());
    let mut seen = Grid::new(w, h, false);
    seen[from] = true;
    let mut queue = VecDeque::from([from]);
    while let Some(p) = queue.pop_front() {
        for d in Dir::ALL {
            let q = p.step(d);
            if seen.get(q) != Some(&false) {
                continue;
            }
            let through = match level.seals.gates.get(&q) {
                Some(g) if !open.contains(&q) => leave && g.from_inside(q, p),
                Some(_) => true,
                None => ground(level, q),
            };
            if through {
                seen[q] = true;
                queue.push_back(q);
            }
        }
    }
    seen
}

/// Opens the gates as a player would: walk from the `<`, strike every stone beside the walk,
/// open its mark's gates, again until nothing opens. The gates in the order they opened, each
/// with whether its inner side was walked to before it opened.
fn play(level: &LevelTemplate) -> (Vec<(Pos, bool)>, Grid<bool>) {
    let mut open = BTreeSet::new();
    let mut order = Vec::new();
    loop {
        let seen = walk(level, up(level), &open, false);
        let struck: BTreeSet<&str> = (level.seals.stones.iter())
            .filter(|(p, _)| Dir::ALL.iter().any(|d| seen.get(p.step(*d)) == Some(&true)))
            .map(|(_, s)| s.mark.as_str())
            .collect();
        let now: Vec<(Pos, &SealGate)> = (level.seals.gates.iter())
            .filter(|(p, g)| !open.contains(*p) && struck.contains(g.mark.as_str()))
            .map(|(p, g)| (*p, g))
            .collect();
        if now.is_empty() {
            return (order, seen);
        }
        for (p, g) in now {
            order.push((p, seen[p.step(g.inner)]));
            open.insert(p);
        }
    }
}

/// The puzzle floors of the sweep.
fn puzzles() -> impl Iterator<Item = &'static Made> {
    swept("grundleas").filter(|f| f.level.id.as_str() == PUZZLE)
}

/// Two or three gates, each with a mark of its own and a stone of it, on a floor no spell leaves.
#[test]
fn every_gate_of_the_puzzle_has_its_own_stone() {
    for f in puzzles() {
        let seals = &f.level.seals;
        assert!((2..=3).contains(&seals.gates.len()), "seed {}", f.seed);
        let marks: BTreeSet<&str> = seals.gates.values().map(|g| g.mark.as_str()).collect();
        assert_eq!(
            marks.len(),
            seals.gates.len(),
            "seed {}: a mark each",
            f.seed
        );
        let stones: BTreeSet<&str> = seals.stones.values().map(|s| s.mark.as_str()).collect();
        assert_eq!(stones, marks, "seed {}", f.seed);
        assert!(f.level.no_teleport, "seed {}", f.seed);
    }
}

/// Struck from the `<` on, every gate opens, none from its inner side first, and the stairs,
/// creatures, and every walkable cell are reached.
#[test]
fn the_puzzle_opens_in_order_until_all_is_reached() {
    for f in puzzles() {
        let level = &f.level;
        let (order, seen) = play(level);
        assert_eq!(order.len(), level.seals.gates.len(), "seed {}", f.seed);
        assert!(order.iter().all(|(_, early)| !early), "seed {}", f.seed);
        let stands =
            (level.stairs.iter().map(|s| s.pos)).chain(level.creatures.iter().map(|c| c.pos));
        let cells = level.terrain.iter().map(|(p, _)| p);
        let all = stands.chain(cells.filter(|p| ground(level, *p)));
        assert_eq!(all.into_iter().find(|p| !seen[*p]), None, "seed {}", f.seed);
    }
}

/// With every gate shut the player walks out to the `<` from any cell.
#[test]
fn every_cell_of_the_puzzle_has_a_way_out() {
    for f in puzzles().take(3) {
        let (level, none) = (&f.level, BTreeSet::new());
        for (p, _) in level.terrain.iter().filter(|(p, _)| ground(level, *p)) {
            let out = walk(level, p, &none, true);
            assert!(out[up(level)], "seed {}: no way out from {p}", f.seed);
        }
    }
}

#[test]
fn nothing_on_the_puzzle_floor_breaks() {
    for f in puzzles() {
        let breaks = |t: &crate::content::TerrainId| {
            let def = CONTENT.terrain(*t);
            def.breaks.is_some() && !def.walkable && !def.transparent
        };
        let found = f.level.terrain.iter().find(|(_, t)| breaks(t));
        assert_eq!(found, None, "seed {}", f.seed);
    }
}

#[test]
fn an_ordinary_floor_has_no_seals_and_lets_spells_leave() {
    let ordinary = generate(&CONTENT, ("ascmearc", 1), "grundleas:4", None).expect("4");
    assert!(ordinary.seals.is_empty() && !ordinary.no_teleport);
}

/// Its kept graph has a region past each gate, the `<`'s first and the `>`'s last.
#[test]
fn a_seal_floor_keeps_its_graph_with_regions() {
    for f in puzzles() {
        let plan = f
            .effort
            .plan
            .as_ref()
            .expect("a rooms floor keeps its graph");
        let seals = |l: &&graph::Link| l.opening == graph::Opening::Seal;
        let gates = plan.links.iter().filter(seals).count();
        assert_eq!(gates, f.level.seals.gates.len(), "seed {}", f.seed);
        let region = |role| {
            let room = plan.rooms.iter().find(|r| r.role == role);
            room.and_then(|r| r.region)
        };
        let ends = [graph::Role::Arrival, graph::Role::Down].map(region);
        assert_eq!(ends, [Some(0), Some(gates as u8)], "seed {}", f.seed);
        let most = plan.rooms.iter().filter_map(|r| r.region).max();
        assert_eq!(most, Some(gates as u8), "seed {}", f.seed);
    }
}

/// The validator's checks, each broken on a floor that passed.
#[test]
fn the_validator_refuses_seals_out_of_order() {
    let level = puzzle(3);
    assert_eq!(validate(&level, &CONTENT), Ok(()));
    let (order, _) = play(&level);
    let (first, _) = order[0];
    let gate = level.seals.gates[&first].clone();
    // The first gate's stone moved behind it: the gate never opens.
    let mut behind = level.clone();
    let inside = first.step(gate.inner);
    let stone = (behind.seals.stones.iter())
        .find(|(_, s)| s.mark == gate.mark)
        .map(|(p, s)| (*p, s.clone()))
        .expect("its stone");
    let floor = behind.terrain[inside];
    behind.terrain[stone.0] = floor;
    behind.seals.stones.remove(&stone.0);
    behind.seals.stones.insert(inside, stone.1.clone());
    behind.terrain[inside] = CONTENT.terrain_id("seal_stone").expect("stone");
    assert!(matches!(
        validate(&behind, &CONTENT),
        Err(Fault::Shut(_) | Fault::Behind(_))
    ));
    // The first gate turned to open from the side of the `<`: its inner side is reached first.
    let mut turned = level.clone();
    turned.seals.gates.insert(
        first,
        SealGate {
            inner: gate.inner.opposite(),
            ..gate.clone()
        },
    );
    assert_eq!(validate(&turned, &CONTENT), Err(Fault::Skipped(first)));
    // A stone of no mark the content has.
    let mut unknown = level.clone();
    unknown.seals.stones.insert(
        stone.0,
        SealStone {
            mark: "nothing".into(),
            struck: false,
        },
    );
    assert_eq!(validate(&unknown, &CONTENT), Err(Fault::Unknown(stone.0)));
}

/// Check 3 alone: a gate whose inner side faces its own wall. No cell across its line on that
/// side is ground but one in front of it, so whoever is past it has no way out, though nothing
/// else on the level is wrong. (A gate turned sideways in a wall is no such trap: its inner side
/// then takes a diagonal bump from either side, `SealGate::from_inside`.)
#[test]
fn every_cell_has_a_way_out_through_a_gate_from_inside() {
    let rows = [
        "#########",
        "#<..#####",
        "#...G..##",
        "#...#####",
        "#########",
    ];
    let sound = hand_built(&rows);
    assert_eq!(validate(&sound, &CONTENT), Ok(()));
    let g = Pos::new(4, 2);
    let mut walled = sound.clone();
    let gate = walled.seals.gates.get_mut(&g).expect("the gate");
    gate.inner = Dir::N;
    let none = BTreeSet::new();
    assert!(!walk(&walled, g.step(Dir::E), &none, true)[up(&walled)]);
    assert_eq!(
        validate(&walled, &CONTENT),
        Err(Fault::NoWayOut(Pos::new(5, 2)))
    );
}

#[test]
fn a_sealed_floor_snapshot() {
    insta::assert_snapshot!(
        "grundleas_seed_1_depth_5_sealed",
        ascii(&puzzle(1), &CONTENT)
    );
}

/// The showcase's sixth floor of the Depths, with the Crown cell: a vault behind a `run` gate.
fn crown_floor(seed: u64) -> LevelTemplate {
    generate(&CONTENT, ("showcase", seed), "depths:6", None).expect("the floor generates")
}

/// The floor's gate of the crown.
fn crown_gate(level: &LevelTemplate) -> (Pos, SealGate) {
    let gates: Vec<_> = (level.seals.gates.iter())
        .filter(|(_, g)| g.mark == "crown")
        .map(|(p, g)| (*p, g.clone()))
        .collect();
    assert_eq!(gates.len(), 1, "{:?}", level.seals);
    gates[0].clone()
}

#[test]
fn a_run_gate_keeps_an_extra_the_floor_never_needs() {
    for seed in 0..8 {
        let level = crown_floor(seed);
        let (g, gate) = crown_gate(&level);
        assert_eq!(CONTENT.terrain(level.terrain[g]).id, "seal_gate", "{seed}");
        let up = up(&level);
        let shut = walk(&level, up, &BTreeSet::new(), false);
        assert!(!shut[g.step(gate.inner)], "{seed}: the cell is behind it");
        for s in &level.stairs {
            assert!(shut[s.pos], "{seed}: a stair at {}", s.pos);
        }
        for c in &level.creatures {
            assert!(shut[c.pos], "{seed}: a creature at {}", c.pos);
        }
        let out = walk(&level, g.step(gate.inner), &BTreeSet::new(), true);
        assert!(out[up], "{seed}: from the cell, the way out");
        assert_eq!(validate(&level, &CONTENT), Ok(()), "{seed}");
    }
}

#[test]
fn check_4_refuses_a_key_behind_a_run_gate() {
    let mut level = crown_floor(1);
    let (g, gate) = crown_gate(&level);
    let key = CONTENT.object_id("skeleton_key").expect("a skeleton key");
    let up = up(&level);
    let lock = crate::door::Lock::new(None);
    let keyed = |level: &LevelTemplate, at: Pos, door: Pos| {
        let mut l = level.clone();
        l.locks.insert(door, lock.clone());
        l.objects.insert(at, vec![crate::object::Stack::one(key)]);
        l
    };
    // A door the floor may lock with its key by the `<`.
    let doors: Vec<Pos> = (level.terrain.iter())
        .filter(|(p, t)| CONTENT.terrain(**t).is_closed_door() && !level.secrets.contains_key(p))
        .map(|(p, _)| p)
        .collect();
    let door = (doors.into_iter())
        .find(|d| validate(&keyed(&level, up, *d), &CONTENT).is_ok())
        .expect("a door that may be locked");
    level = keyed(&level, g.step(gate.inner), door);
    assert_eq!(validate(&level, &CONTENT), Err(Fault::NoKey(door)));
}

#[test]
fn check_4_refuses_a_run_gate_reached_from_its_inner_side() {
    let mut level = crown_floor(2);
    let (g, gate) = crown_gate(&level);
    // Turned about, the gate's inner side is the antechamber the `<` reaches.
    let back = SealGate {
        inner: gate.inner.opposite(),
        ..gate
    };
    level.seals.gates.insert(g, back);
    assert_eq!(validate(&level, &CONTENT), Err(Fault::Skipped(g)));
}

/// The cells behind a gate: walked from the cell on its inner side, every gate shut.
fn behind(level: &LevelTemplate, g: Pos, gate: &SealGate) -> Grid<bool> {
    walk(level, g.step(gate.inner), &BTreeSet::new(), false)
}

/// On the crown floors with a loop (`loops.rs`: their joined graph has as many links as rooms or
/// more) no loop opens a way past the gate of the crown: the player's walk from the `<`, every
/// gate shut, reaches none of the cells behind it.
#[test]
fn a_loop_never_opens_a_way_past_a_run_gate() {
    let mut looped = 0;
    for f in swept("depths").filter(|f| f.depth == 6) {
        let plan = f
            .effort
            .plan
            .as_ref()
            .expect("a rooms floor keeps its graph");
        looped += u32::from(plan.links.len() >= plan.rooms.len());
        let (g, gate) = crown_gate(&f.level);
        let shut = walk(&f.level, up(&f.level), &BTreeSet::new(), false);
        let inside = behind(&f.level, g, &gate);
        let past = (inside.iter()).find(|(p, b)| **b && shut[*p]);
        assert_eq!(past, None, "seed {}", f.seed);
    }
    assert!(looped > 0);
}

/// Check 3 asks no way out of a sealed room, which waits in the rock to be dug to: the first floor
/// here has one and a stone of the crown, and stands at the first attempt. Nor that a mimic in it
/// be reached: it is found with the room. Any other creature there is out of reach.
#[test]
fn a_sealed_room_beside_a_seal_is_no_fault() {
    let sealed = |r: &crate::content::SpecialRoom| CONTENT.room_effect(r.effect).sealed.is_some();
    let made = (0..400).find_map(|seed| {
        let at = ("showcase", seed);
        let (made, effort) = generate_measured(&CONTENT, at, "depths:7", Finder::NONE);
        let level = made
            .ok()
            .filter(|l| effort.attempts == 1 && !l.seals.is_empty())?;
        let room = level.rooms.iter().find(|r| sealed(r))?.clone();
        Some((level, room))
    });
    let (level, room) = made.expect("a sealed room beside a seal");
    let at = room.min.step(Dir::SE);
    let mimic = CONTENT.mimic_at(7);
    let goblin = CONTENT.creature_id("goblin");
    for (creature, fault) in [(mimic, None), (goblin, Some(Fault::Behind(at)))] {
        let creature = creature.expect("a creature");
        let mut kept = level.clone();
        kept.creatures.push(CreatureSpawn::bare(creature, at));
        assert_eq!(validate(&kept, &CONTENT).err(), fault);
    }
}

#[test]
fn check_4_refuses_a_loop_past_a_run_gate() {
    // The first crown floor with a short straight passage to dig from a cell behind the gate to
    // ground the `<` reaches, never through the gate itself.
    let (level, g, dug) = (0..200)
        .find_map(|seed| {
            let level = crown_floor(seed);
            let (g, gate) = crown_gate(&level);
            let shut = walk(&level, up(&level), &BTreeSet::new(), false);
            let inside = behind(&level, g, &gate);
            let cells = (inside.iter()).filter(|(_, b)| **b).map(|(p, _)| p);
            let passage = (cells.flat_map(|from| crate::mapgen::CARDINALS.map(|d| (from, d))))
                .filter_map(|(from, d)| {
                    let mut dug = Vec::new();
                    let mut q = from.step(d);
                    while level.terrain.get(q).is_some() && dug.len() < 6 {
                        if shut[q] {
                            return Some(dug);
                        }
                        dug.push(q);
                        q = q.step(d);
                    }
                    None
                })
                .filter(|dug| !dug.is_empty() && !dug.contains(&g))
                .min_by_key(|dug| dug.len());
            passage.map(|dug| (level, g, dug))
        })
        .expect("a floor with a passage to dig");
    let mut looped = level.clone();
    let floor = CONTENT.terrain_id("floor").expect("floor");
    for q in dug {
        looped.terrain[q] = floor;
    }
    assert_eq!(validate(&looped, &CONTENT), Err(Fault::Skipped(g)));
}

/// A level built by hand from `rows` on the crown floor's content: `#` adamant, `.`
/// floor, `<` the floor's up stair, `G` a gate of the crown with its inner side to the east;
/// nothing else on it.
fn hand_built(rows: &[&str]) -> LevelTemplate {
    let mut level = crown_floor(0);
    let up = up(&level);
    let stair = level.terrain[up];
    let floor = CONTENT.terrain_id("floor").expect("floor");
    let wall = CONTENT.terrain_id("adamant").expect("adamant");
    let gate = CONTENT.seals().gate;
    let (w, h) = (rows[0].len() as i32, rows.len() as i32);
    level.terrain = Grid::new(w, h, wall);
    level.stairs.retain(|s| s.dir == StairsDir::Up);
    level.seals.gates.clear();
    level.seals.stones.clear();
    level.creatures.clear();
    level.objects.clear();
    level.monsters.clear();
    level.locks.clear();
    level.secrets.clear();
    level.hidden.clear();
    for (y, row) in rows.iter().enumerate() {
        for (x, c) in row.chars().enumerate() {
            let p = Pos::new(x as i32, y as i32);
            level.terrain[p] = match c {
                '.' => floor,
                '<' => {
                    level.stairs[0].pos = p;
                    stair
                }
                'G' => {
                    let mark = "crown".into();
                    let inner = Dir::E;
                    level.seals.gates.insert(p, SealGate { mark, inner });
                    gate
                }
                _ => wall,
            };
        }
    }
    level
}

/// A diagonal gap past a `run` gate: the player walks eight ways, so ground the `<`
/// reaches diagonally beside a cell behind the gate, the two cells between them wall, is a way
/// past it. Without the gap the level is sound; with it the validator refuses it.
#[test]
fn check_4_refuses_a_diagonal_gap_past_a_run_gate() {
    let sound = hand_built(&[
        "#########",
        "#<..#####",
        "#...#..##",
        "#...G..##",
        "#...#####",
        "#.......#",
        "#########",
    ]);
    assert_eq!(validate(&sound, &CONTENT), Ok(()));
    let gap = hand_built(&[
        "#########",
        "#<..#####",
        "#...#..##",
        "#...G..##",
        "#...###.#",
        "#.......#",
        "#########",
    ]);
    let (g, gate) = (Pos::new(4, 3), Dir::E);
    let walked = walk(&gap, up(&gap), &BTreeSet::new(), false);
    assert!(walked[g.step(gate)], "the player walks past the gate");
    assert_eq!(validate(&gap, &CONTENT), Err(Fault::Skipped(g)));
}
